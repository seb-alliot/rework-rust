//! Telling who takes part in a call that it starts.
use runique::prelude::*;

use base_database::db::now;
use discord_shared::{
    failures::Failed,
    language::{said, said_with},
    servers,
};
use entities_team::staff_call;
use guild_core::language;
use guild_planning_reminders::starting_calls::{claim, people, starting};
use member_notifications::{
    kinds::CALL_STARTED,
    sending::{Notice, Severity, Ways, send_to_each},
};

/// The page of the dashboard it leads to.
const PLANNING: &str = "/planning";

pub async fn announce(engine: &AEngine) -> Result<(), Failed> {
    let (db, now) = (&engine.db, now());
    for call in starting(db, now).await? {
        if !servers::is_still_served(&call.guild_id).await {
            continue;
        }
        if let Err(error) = announce_one(db, &call, now).await {
            tracing::error!(%error, call = call.id, "début d'appel non annoncé");
        }
    }
    Ok(())
}

async fn announce_one(db: &ADb, call: &staff_call::Model, now: NaiveDateTime) -> Result<(), DbErr> {
    // Read first: once claimed, the call isn't announced again.
    let user_ids = people(db, call).await?;
    if !claim(db, call, now).await? {
        return Ok(());
    }
    let lang = language::chosen(db, &call.guild_id).await;
    let mut message = said_with(lang, "ntf_call_started_body", &[("title", &call.title)]);
    if let Some(channel_id) = call
        .discord_channel_id
        .as_deref()
        .filter(|id| !id.is_empty())
    {
        let channel = format!("<#{channel_id}>");
        let join = said_with(lang, "ntf_call_started_channel", &[("channel", &channel)]);
        message.push('\n');
        message.push_str(&join);
    }
    let title = said(lang, "ntf_call_started_title");
    let notice = Notice {
        guild_id: &call.guild_id,
        user_id: "",
        kind: &CALL_STARTED,
        title: &title,
        message: &message,
        severity: Severity::Info,
        link: Some(PLANNING),
        actor_id: None,
        data: None,
    };
    let user_ids = user_ids.iter().map(String::as_str);
    send_to_each(db, user_ids, &notice, Ways::default).await;
    Ok(())
}
