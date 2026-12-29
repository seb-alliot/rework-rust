//! `/api/dashboard/guilds/{guild_id}/events/{event_id}`: the quizzes, flag
//! hunts and other events of a server.
//!
//! The bot answers what the members do on Discord, publishes an event when its date
//! comes, and hides the eggs of a hunt.
pub mod changes;
pub mod closing;
pub mod contents;
pub mod creation;
mod dates;
pub mod formulaires;
mod on_discord;
pub mod public_quiz;
pub mod publication;
pub mod quiz_answers;
pub mod quiz_steps;
pub mod reading;
pub mod registrations;
mod routes;
mod seasonal_settings;
pub mod statistics;
pub mod tournament;

pub use routes::routes;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base_bot::told::live_updates::{self, tell_pages};
use base_cache::shared_with_bot::forget_server_at_once;
use base_discord_people::identities;
use base_web::response::Failure;
use entities_community_life::event::{Column, Entity, EventType, Model};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

const EVENTS: &str = "events";
const ICON_SIZE: u16 = 128;
const USUAL_SERVER_NAME: &str = "Kotbo Server";

/// The name and the icon of a server, as its public pages show them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownServer {
    guild_name: String,
    guild_icon: Option<String>,
}

async fn shown_server(guild_id: &str) -> ShownServer {
    let (name, guild_icon) = identities::of_server(guild_id, ICON_SIZE)
        .await
        .unwrap_or_default();
    let guild_name = if name.is_empty() {
        USUAL_SERVER_NAME.to_string()
    } else {
        name
    };
    ShownServer {
        guild_name,
        guild_icon,
    }
}

#[derive(Deserialize)]
pub struct EventInPath {
    pub event_id: String,
}

/// The kind of the event `id`. Refuses a server where the module is off, and
/// an event of another server: an identifier alone opens nothing.
async fn kind_of(db: &ADb, member: &InGuild, id: &str) -> Result<EventType, Failure> {
    let data_id = data_of(db, member).await?;
    let kind: Option<EventType> = search!(Entity => Id eq id, GuildId eq data_id)
        .into_select()
        .select_only()
        .column(Column::Kind)
        .into_tuple()
        .one(db)
        .await?;
    kind.ok_or_else(event_not_found)
}

/// The server whose events the member's server shows. Refuses a server where the
/// module is off.
async fn data_of(db: &ADb, member: &InGuild) -> Result<String, Failure> {
    Sections::of(db, member, EVENTS).await?;
    Ok(data_server(db, &member.guild_id).await)
}

/// The event `id`, refused as `kind_of` does.
async fn own_event(db: &ADb, member: &InGuild, id: &str) -> Result<Model, Failure> {
    let data_id = data_of(db, member).await?;
    let event = search!(Entity => Id eq id, GuildId eq data_id).first(db);
    event.await?.ok_or_else(event_not_found)
}

/// Has the bot read the server again, and the pages open on it too.
async fn tell_change(engine: &AEngine, guild_id: &str) {
    forget_server_at_once(engine, guild_id).await;
    tell_pages(guild_id, live_updates::EVENTS);
}

fn bad_request(key: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(key))
}

fn event_not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.event_not_found"))
}
