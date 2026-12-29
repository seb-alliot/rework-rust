//! What is changed of the journals: the events published, how and where, and which
//! changes of the server are kept.
// Bot: modules/logs.ts and auditEvents.ts.
pub mod events;
pub mod kept_changes;
pub mod publication;
pub mod trial;

use runique::{
    prelude::{serde_json::Value, *},
    translation::{t, tf},
    utils::aliases::ADb,
};

use crate::LOGS;
use base_discord::{DiscordError, server_content::channels};
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use guild_core::{access::InGuild, features::sections::Sections};

/// Refuses who may neither manage the server nor set the journals.
async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of(db, member, LOGS).await?.rights(LOGS);
    if member.access.can_manage_settings() || rights.can_configure {
        return Ok(());
    }
    let why = t("api.logs_admins_only");
    Err(Failure::refused(StatusCode::FORBIDDEN, &why))
}

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

fn refused_about(why: &str, about: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &tf(why, &[about]))
}

/// Whether the journals can go in the channel: one of the server, not a thread. The
/// channel of another one would get what happens here.
async fn takes_journals(guild_id: &str, channel_id: &str) -> Result<bool, DiscordError> {
    if !is_discord_id(channel_id) {
        return Ok(false);
    }
    let channel = channels::to_write_in(guild_id, channel_id).await?;
    Ok(channel.is_some_and(|channel| !channel.is_thread()))
}

/// The channel sent, an identifier written as a text or a number; `None` for none.
fn channel_sent(sent: Option<&Value>) -> Option<String> {
    match sent? {
        Value::Null => None,
        Value::String(id) if id.is_empty() => None,
        Value::String(id) => Some(id.clone()),
        other => Some(other.to_string()),
    }
}
