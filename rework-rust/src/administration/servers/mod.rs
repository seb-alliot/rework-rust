//! `/api/admin/guilds/{guild_id}`: what Kotbo's administrators change on a
//! server. What asks Discord or Stripe stays with the bot.
pub mod access;
pub mod billing;
pub mod gift;
pub mod setup;
pub mod staff_servers;

use runique::prelude::serde_json::Value;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::{Admin, Decision, server_names};
use crate::common::{request::GuildInPath, response::Failure};

/// Refuses for a server the database doesn't know.
fn unknown() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.server_not_registered"))
}

/// The server the path names, for one that must be known already.
fn server_in(path: GuildInPath) -> Result<String, Failure> {
    path.guild_id.ok_or_else(unknown)
}

/// The server's name, for the journal.
async fn name_of(db: &ADb, guild_id: &str) -> String {
    let name = server_names::of(db, &HashSet::from([guild_id])).await;
    let name = name.unwrap_or_else(|error| {
        // What was decided is done: it must be written down, name or not.
        tracing::warn!(%error, guild_id, "nom du serveur illisible");
        HashMap::new()
    });
    match name.get(guild_id) {
        Some(name) => name.clone(),
        None => format!("Serveur {guild_id}"),
    }
}

/// Writes in the journal what was done to a server.
async fn log(
    db: &ADb,
    admin: &Admin,
    action: &str,
    guild_id: &str,
    summary: String,
    metadata: Option<Value>,
) {
    let decision = Decision {
        action,
        target_type: Some("guild"),
        target_id: Some(guild_id),
        summary,
        metadata,
    };
    admin.log(db, decision).await;
}
