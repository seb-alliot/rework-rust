//! The buttons of the thread: the member's, then those of the staff.
// Bot: convocationService.ts, `handleConvocationButton`.
use runique::prelude::*;
use twilight_model::guild::Permissions;

use super::{CLOSED, find, form, mark_answered, shown, text};
use crate::rights;
use base_database::db::now;
use base_discord::{
    requests::messages::{Mentions, Message},
    server_content::threads::{ThreadState, set_state},
};
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};
use entities_team::convocation::{ActiveModel, Model};

/// What it does follows, then the identifier of the convocation.
pub const PREFIX: &str = "convoc:";

pub async fn press(call: &ComponentCall) -> Result<(), Failed> {
    let (db, lang) = (&call.engine.db, call.lang);
    let pressed = call.custom_id.strip_prefix(PREFIX).unwrap_or_default();
    let (action, id) = pressed.split_once(':').unwrap_or((pressed, ""));
    let refuse = async |why: &str| {
        let refusal = Message::text(text(lang, why, &[]));
        call.answer_privately(&refusal).await
    };
    let Some(summoned) = find(db, call.guild_id.as_deref(), id).await? else {
        return refuse("not_found").await;
    };
    if summoned.status == CLOSED {
        return refuse("is_closed").await;
    }
    if matches!(action, "propose" | "now") {
        if call.user_id != summoned.user_id {
            return refuse("only_member").await;
        }
        if action == "propose" {
            return call.open_form(&form::blank(&summoned.id, lang)).await;
        }
        mark_answered(db, &summoned.id).await?;
        let values = [
            ("user", summoned.user_id.as_str()),
            ("staff", summoned.staff_id.as_str()),
        ];
        let is_free = text(lang, "now", &values);
        return call
            .answer(&shown::answer_to_weigh(&summoned, is_free, lang))
            .await;
    }
    if !rights::has(call, Permissions::MODERATE_MEMBERS) {
        return refuse("staff_only").await;
    }
    match action {
        "accept" => decide(call, &summoned, true).await,
        "refuse" => decide(call, &summoned, false).await,
        "close" => close(call, summoned).await,
        _ => Ok(()),
    }
}

/// Writes the verdict under what the member suggested, then tells them.
async fn decide(call: &ComponentCall, summoned: &Model, accepted: bool) -> Result<(), Failed> {
    let lang = call.lang;
    let verdict = if accepted {
        "verdict_accepted"
    } else {
        "verdict_refused"
    };
    let verdict = text(lang, verdict, &[("user", &call.user_id)]);
    let suggested = call.message.as_ref();
    let suggested = suggested.map_or("", |message| message.content.as_str());
    let decided = Message::text(format!("{suggested}\n\n{verdict}")).with_components(Vec::new());
    call.update(decided).await?;

    let user_id = summoned.user_id.as_str();
    let told = if accepted {
        let waiting = summoned.waiting_channel_id.as_deref();
        let waiting = waiting.map_or_else(String::new, |channel_id| {
            text(lang, "accepted_waiting", &[("channel", channel_id)])
        });
        let values = [("user", user_id), ("waiting", waiting.as_str())];
        text(lang, "accepted_followup", &values)
    } else {
        text(lang, "refused_followup", &[("user", user_id)])
    };
    let told = Message::text(told).notifying(Mentions::of_member(user_id));
    call.answer(&told).await
}

async fn close(call: &ComponentCall, summoned: Model) -> Result<(), Failed> {
    let lang = call.lang;
    let closed = ActiveModel {
        id: Set(summoned.id),
        status: Set(CLOSED.to_string()),
        closed_at: Set(Some(now())),
        ..<ActiveModel as Default>::default()
    }
    .update(&call.engine.db)
    .await?;
    let told = text(lang, "closed_by", &[("user", &call.user_id)]);
    call.answer(&Message::text(told)).await?;
    shown::refresh(&closed, lang).await;
    if let Some(place) = call.place()
        && place.is_thread
    {
        let state = ThreadState {
            is_locked: Some(true),
            is_archived: Some(true),
        };
        if let Err(error) = set_state(place.channel_id, state, "").await {
            tracing::warn!(%error, convocation = closed.id, "fil d'une convocation non fermé");
        }
    }
    Ok(())
}
