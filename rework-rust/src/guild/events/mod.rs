//! `/api/dashboard/guilds/{guild_id}/events/{event_id}`: the quizzes, flag
//! hunts and other events of a server.
//!
//! Only what the database alone answers is here: reading the events, creating
//! a draft, its questions and its challenges, the statistics of an event, the removal of a registration, the
//! board of a tournament and the public state of a quiz. Changing, publishing
//! and running an event stay with the bot, which posts it on Discord.
pub mod contents;
pub mod creation;
pub mod public_quiz;
pub mod reading;
pub mod registrations;
mod seasonal_settings;
pub mod statistics;
pub mod tournament;

use runique::{prelude::*, translation::t, utils::aliases::ADb};

use crate::{
    common::response::Failure,
    entities::event::{Column, Entity, EventType},
    guild::{access::InGuild, features::sections::Sections, network::data_server},
};

const EVENTS: &str = "events";

#[derive(Deserialize)]
pub struct EventInPath {
    pub(super) event_id: String,
}

/// The kind of the event `id`. Refuses a server where the module is off, and
/// an event of another server: an identifier alone opens nothing.
async fn kind_of(db: &ADb, member: &InGuild, id: &str) -> Result<EventType, Failure> {
    Sections::of(db, member, EVENTS).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let kind: Option<EventType> = Entity::find_by_id(id)
        .select_only()
        .column(Column::Kind)
        .filter(Column::GuildId.eq(data_id))
        .into_tuple()
        .one(db)
        .await?;
    kind.ok_or_else(|| Failure::refused(StatusCode::NOT_FOUND, &t("api.event_not_found")))
}
