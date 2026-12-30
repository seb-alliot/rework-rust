//! What is said of a request: its notice in the channel of the requests, with its buttons
//! until it is decided, then a private message to the member.
use runique::prelude::*;
use runique::translation::Lang;

use crate::{
    announcement::say,
    stored::{self, Terms},
};
use base_discord::{
    requests::messages::{
        self, Message,
        components::{Button, Component, Style},
    },
    server_content::{channels, server},
};
use base_scheduling::background::run_in_background;
use base_writing::format::grouped_number;
use entities_games::{
    lottery::Model as Lottery,
    lottery_purchase::{ActiveModel, Column, Entity, Model},
};
use guild_core::language;

/// Who asks for how many tickets, and for what.
fn notice_of(lottery: &Lottery, request: &Model, lang: Lang) -> String {
    let cost = match stored::offer(&request.offer).map(|offer| offer.terms) {
        Some(Terms::Custom { label, .. }) => label,
        _ => "?",
    };
    let tickets = grouped_number(request.tickets.into(), lang.code());
    let values = [
        ("user", format!("<@{}>", request.user_id)),
        ("tickets", tickets),
        ("title", lottery.title.clone()),
        ("cost", cost.to_string()),
    ];
    let values = values.each_ref().map(|(key, value)| (*key, value.as_str()));
    say(lang, "lottery_request_notice", &values)
}

/// Shows the request to the staff, with what accepts or refuses it. It fails for nobody:
/// the request is kept, and the dashboard shows it too.
pub(crate) async fn post(db: &ADb, lottery: &Lottery, request: &Model, lang: Lang) {
    let Some(channel_id) = lottery.request_channel_id.as_deref() else {
        return;
    };
    if let Err(why) = try_to_post(db, lottery, request, channel_id, lang).await {
        tracing::warn!(why, request = %request.id, "demande de billet non postée");
    }
}

async fn try_to_post(
    db: &ADb,
    lottery: &Lottery,
    request: &Model,
    channel_id: &str,
    lang: Lang,
) -> Result<(), String> {
    let channel = channels::to_write_in(&lottery.guild_id, channel_id).await;
    if channel.map_err(|error| error.to_string())?.is_none() {
        return Ok(());
    }
    let button = |style: Style, action: &str, label: &str| {
        let custom_id = format!("lottery:{action}:{}:{}", lottery.id, request.id);
        Button::new(style, custom_id, say(lang, label, &[]))
    };
    let buttons = vec![
        button(Style::Success, "accept", "lottery_request_button_accept"),
        button(Style::Danger, "reject", "lottery_request_button_reject"),
    ];
    let message = Message::text(notice_of(lottery, request, lang))
        .with_components(vec![Component::buttons(buttons)]);
    let message_id = messages::post(channel_id, &message)
        .await
        .map_err(|error| error.to_string())?;
    Entity::update_many()
        .set(ActiveModel {
            notice_message_id: Set(Some(message_id)),
            ..Default::default()
        })
        .filter(Column::Id.eq(request.id.as_str()))
        .exec(db)
        .await
        .map_err(|error| error.to_string())?;
    Ok(())
}

/// Writes `outcome` under the notice of the request, whose buttons go. A notice removed
/// by hand is no failure.
async fn close(lottery: &Lottery, request: &Model, outcome: &str, lang: Lang) {
    let (Some(channel_id), Some(message_id)) =
        (&lottery.request_channel_id, &request.notice_message_id)
    else {
        return;
    };
    let notice = notice_of(lottery, request, lang);
    let message = Message::text(format!("{notice}\n{outcome}")).with_components(Vec::new());
    if let Err(error) = messages::edit(channel_id, message_id, &message).await {
        tracing::debug!(%error, request = %request.id, "avis de demande non mis à jour");
    }
}

/// Tells the member; one who takes no private messages isn't told.
async fn tell_member(lottery: &Lottery, request: &Model, is_accepted: bool, lang: Lang) {
    let title = ("title", lottery.title.as_str());
    let text = if is_accepted {
        let tickets = grouped_number(request.tickets.into(), lang.code());
        let values = [("tickets", tickets.as_str()), title];
        say(lang, "lottery_request_accepted_dm", &values)
    } else {
        say(lang, "lottery_request_rejected_dm", &[title])
    };
    let server = server::server(&lottery.guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let name = server.map_or("", |server| server.name.as_str());
    let sent_from = say(lang, "y3_patch_sent_from", &[("server", name)]);
    let told = messages::tell(&request.user_id, Message::text(text), &sent_from).await;
    if let Err(refusal) = told {
        tracing::debug!(%refusal, request = %request.id, "membre non prévenu de la décision");
    }
}

/// Tells the member and the channel of the requests what was decided, and by whom.
pub(super) async fn tell_decision(
    db: &ADb,
    lottery: &Lottery,
    request: &Model,
    is_accepted: bool,
    staff_id: &str,
) {
    let lang = language::spoken_on(db, &lottery.guild_id).await;
    let name = if is_accepted {
        "lottery_request_notice_accepted"
    } else {
        "lottery_request_notice_rejected"
    };
    let staff = format!("<@{staff_id}>");
    let outcome = say(lang, name, &[("staff", &staff)]);
    tokio::join!(
        tell_member(lottery, request, is_accepted, lang),
        close(lottery, request, &outcome, lang)
    );
}

/// Once the lottery is drawn or called off, the notices of the requests nobody decided on
/// lose their buttons.
pub(crate) fn expire_notices_aside(db: &ADb, lottery: &Lottery) {
    if lottery.request_channel_id.is_none() {
        return;
    }
    let (db, lottery) = (db.clone(), lottery.clone());
    run_in_background("demandes de billets closes", async move {
        let expired = Entity::find()
            .filter(Column::LotteryId.eq(lottery.id.as_str()))
            .filter(Column::Status.eq("REJECTED"))
            .filter(Column::DecidedBy.is_null())
            .filter(Column::NoticeMessageId.is_not_null())
            .all(&db)
            .await?;
        if expired.is_empty() {
            return Ok::<(), DbErr>(());
        }
        let lang = language::spoken_on(&db, &lottery.guild_id).await;
        let outcome = say(lang, "lottery_request_notice_expired", &[]);
        for request in &expired {
            close(&lottery, request, &outcome, lang).await;
        }
        Ok(())
    });
}
