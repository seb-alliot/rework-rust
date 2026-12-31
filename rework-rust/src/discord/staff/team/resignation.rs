//! `/demission`: a member of the staff asks to leave it, and those in charge are told
//! (`apps/bot/src/commands/admin/demission.ts`).
use runique::{prelude::*, sea_orm::ActiveValue::Unchanged};

use base_discord::{
    requests::messages::{Embed, Message, tell},
    server_content::emojis::Emojis,
};
use base_writing::format::iso_date;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{
        forms::{Form, TextField},
        panels::{PRIMARY, refusal},
    },
    sending::calls::{Call, CommandCall, FormCall},
    server::servers::team_server,
};
use entities_team::{staff_member, staff_resignation as resignation};
use guild_core::{network::data_server_of, user::access::tutors_in_staff};
use guild_staff::team::resignation_changes::{self, Asked, tell_those_in_charge, waiting};

pub const FORM: &str = "modal:resignation:open";
const REASON: &str = "reason";

pub async fn open_form(call: &CommandCall) -> Result<(), Failed> {
    const LONGEST_REASON: u16 = 500;

    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    let db = &call.engine.db;
    let team_id = team_server(&call.engine, guild_id).await?;
    let data_id = data_server_of(db, &team_id, resignation::Entity).await;
    let line: Option<String> = search!(staff_member::Entity =>
        GuildId eq data_id.as_str(), UserId eq call.user_id.as_str(), asc CreatedAt)
    .into_select()
    .select_only()
    .column(staff_member::Column::Id)
    .into_tuple()
    .one(db)
    .await?;
    let Some(line) = line else {
        return refuse(call, "b2_access_denied", "b2_not_staff").await;
    };
    if waiting(&data_id, &line).one(db).await?.is_some() {
        return refuse_second(call).await;
    }

    let word = |name: &str| said(call.lang, &format!("b2_demission_modal_{name}"));
    let reason = TextField::paragraph(REASON)
        .hint(word("placeholder"))
        .at_most(LONGEST_REASON);
    let form = Form::new(FORM, word("title")).with(word("label"), reason);
    call.open_form(&form).await
}

async fn refuse_second(call: &Call) -> Result<(), Failed> {
    refuse(
        call,
        "b2_demission_existing_title",
        "b2_demission_existing_desc",
    )
    .await
}

async fn refuse(call: &Call, title: &str, why: &str) -> Result<(), Failed> {
    let emojis = Emojis::of_discord().await;
    let (title, why) = (said(call.lang, title), said(call.lang, why));
    call.answer_privately(&refusal(&emojis, &title, &why)).await
}

/// The form is sent.
pub async fn ask(call: &FormCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let told = match write(call, guild_id).await {
        Ok(told) => told,
        Err(error) => {
            tracing::error!(%error, guild_id, "demande de démission non enregistrée");
            "x2_ih_resign_error"
        }
    };
    call.edit_answer(&Message::text(said(call.lang, told)))
        .await
}

/// The text that tells what became of it.
async fn write(call: &FormCall, guild_id: &str) -> Result<&'static str, DbErr> {
    let db = &call.engine.db;
    let team_id = team_server(&call.engine, guild_id).await?;
    if tutors_in_staff(db, &call.user_id, &team_id)
        .await?
        .is_none()
    {
        return Ok("x2_ih_resign_not_staff");
    }
    let data_id = data_server_of(db, &team_id, resignation::Entity).await;
    let reason = call.text(REASON).unwrap_or_default();
    let asked = match resignation_changes::open(db, &data_id, &call.user_id, reason).await? {
        Asked::Now(_, asked) => asked,
        Asked::Before(_) => return Ok("b2_demission_existing_desc"),
        Asked::NotInStaff => return Ok("x2_ih_resign_not_staff"),
    };

    // It is asked for: what follows only tells of it.
    confirm(call, &asked).await;
    let title = said(call.lang, "x2_ih_resign_notify_title");
    let values = [
        ("username", call.user.name.as_str()),
        ("userId", &call.user_id),
        ("reason", reason),
    ];
    let message = said_with(call.lang, "x2_ih_resign_notify_message", &values);
    let told = tell_those_in_charge(db, &team_id, &call.user_id, &asked, &title, &message).await;
    if let Err(error) = told {
        tracing::warn!(%error, "demande de démission non annoncée");
    }
    Ok("x2_ih_resign_submitted")
}

/// Writes to the member, whose conversation may be closed.
async fn confirm(call: &FormCall, asked: &resignation::Model) {
    let server = call.server_name().await;
    let from = server.as_deref().map(|name| {
        said_with(
            call.lang,
            "x2_ih_resign_dm_footer_server",
            &[("name", name)],
        )
    });
    let foot = [
        ("id", asked.id.as_str()),
        ("server", from.as_deref().unwrap_or_default()),
    ];
    let reason = [("reason", asked.reason.as_str())];
    let embed = Embed {
        title: said(call.lang, "x2_ih_resign_dm_title"),
        description: Some(said_with(call.lang, "x2_ih_resign_dm_desc", &reason)),
        color: PRIMARY,
        footer: Some(said_with(call.lang, "x2_ih_resign_dm_footer", &foot)),
        timestamp: iso_date(&asked.created_at),
        ..Embed::default()
    };
    let origin = [("server", server.as_deref().unwrap_or_default())];
    let origin = said_with(call.lang, "y3_patch_sent_from", &origin);
    let Ok(message_id) = tell(&call.user_id, Message::embed(embed), &origin).await else {
        return;
    };
    let kept = resignation::ActiveModel {
        id: Unchanged(asked.id.clone()),
        discord_mp_message_id: Set(Some(message_id)),
        ..Default::default()
    };
    if let Err(error) = kept.update(&call.engine.db).await {
        tracing::warn!(%error, "message privé de la démission non retenu");
    }
}
