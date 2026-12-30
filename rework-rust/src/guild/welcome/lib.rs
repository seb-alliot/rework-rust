//! `/api/dashboard/guilds/{guild_id}/announcement` and `…/welcome-thread`:
//! what the bot says to a member who arrives, leaves or boosts, and the
//! thread it opens to walk a newcomer through the server.
//!
//! The bot speaks when a member arrives; here its settings are read and written.
mod card_design;
pub mod link_buttons;
mod message_changes;
pub mod messages;
mod routes;
mod sent_pages;
mod sent_steps;
pub mod thread;
mod thread_changes;
pub mod thread_rows;

pub use message_changes::save as save_messages;
pub use routes::routes;
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Map, Value},
        *,
    },
    translation::t,
};

use base_discord::server_content::choices::are_of_server;
use base_web::response::Failure;
use guild_core::{
    access::{Doing, InGuild},
    features::sections::{self, Sections},
};

/// The module, and its section.
const WELCOME: &str = "welcome_goodbye";

/// Refuses a server where the welcome is off, and what the member may not do in the
/// section. These settings name channels and roles: each server of a network keeps its
/// own.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<(), Failure> {
    let rights = Sections::of(db, member, WELCOME).await?.rights(WELCOME);
    if member.access.can_manage_settings() {
        return Ok(());
    }
    match doing {
        Doing::Reading if !rights.can_view => Err(sections::closed(WELCOME)),
        Doing::Writing if !rights.can_configure => Err(sections::admins_only()),
        Doing::Removing if !rights.can_delete => Err(sections::admins_only()),
        _ => Ok(()),
    }
}

fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

/// Refuses a channel or a role newly chosen that isn't the server's: `channels` and
/// `roles` name the settings that hold one.
async fn check_chosen(
    guild_id: &str,
    current: &Value,
    sent: &Map<String, Value>,
    channels: &[&str],
    roles: &[&str],
) -> Result<(), Failure> {
    let channels = newly_chosen(current, sent, channels);
    let roles = newly_chosen(current, sent, roles);
    if are_of_server(guild_id, &channels, &roles).await? {
        return Ok(());
    }
    Err(bad_request("api.choice_not_on_server"))
}

fn newly_chosen<'a>(
    current: &Value,
    sent: &'a Map<String, Value>,
    settings: &[&str],
) -> Vec<&'a str> {
    let chosen = settings.iter().filter_map(|name| {
        let id = sent.get(*name)?.as_str()?;
        (!id.is_empty() && current[*name] != *id).then_some(id)
    });
    chosen.collect()
}
