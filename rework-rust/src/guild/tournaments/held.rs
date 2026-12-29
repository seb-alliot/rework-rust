//! Who changes a tournament, and a tournament held while it is changed: a member doesn't
//! sign up once it has started, two clicks don't start it twice.
use runique::sea_orm::DatabaseTransaction;
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    TOURNAMENTS,
    loading::{FINISHED, RUNNING},
    refused,
};
use base_database::db::now;
use base_web::response::Failure;
use entities_community_life::tournament::{ActiveModel, Column, Entity, Model};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

pub const DRAFT: &str = "DRAFT";
pub const REGISTRATION: &str = "REGISTRATION";
pub const CANCELLED: &str = "CANCELLED";

/// Not started yet: who plays may still change.
pub const OPEN: [&str; 2] = [DRAFT, REGISTRATION];
pub const STARTED: [&str; 2] = [RUNNING, FINISHED];
/// Someone may still take the place of an entrant.
pub const NOT_CANCELLED: [&str; 4] = [DRAFT, REGISTRATION, RUNNING, FINISHED];

pub fn is_started(tournament: &Model) -> bool {
    STARTED.contains(&tournament.status.as_str())
}

/// Refuses a server where the module is off, and who doesn't manage the server. Gives the
/// server whose data this one uses.
pub async fn enter(db: &ADb, member: &InGuild) -> Result<String, Failure> {
    Sections::of(db, member, TOURNAMENTS).await?;
    if !member.access.can_manage_settings() {
        return Err(refused(StatusCode::FORBIDDEN, "tournament_forbidden"));
    }
    Ok(data_server(db, &member.guild_id).await)
}

/// The tournament `id` of the server.
pub async fn read(db: &ADb, data_id: &str, id: &str) -> Result<Model, Failure> {
    let found = search!(Entity => Id eq id, GuildId eq data_id).first(db);
    found.await?.ok_or_else(not_found)
}

pub fn not_found() -> Failure {
    refused(StatusCode::NOT_FOUND, "tournament_not_found")
}

/// Holds the tournament until the transaction ends when it is in one of `statuses`;
/// `None` in another one.
pub async fn hold(
    transaction: &DatabaseTransaction,
    data_id: &str,
    id: &str,
    statuses: &[&str],
) -> Result<Option<Model>, DbErr> {
    let held = Entity::update_many()
        .set(ActiveModel {
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(id))
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.is_in(statuses.iter().copied()))
        .exec_with_returning(transaction)
        .await?;
    Ok(held.into_iter().next())
}
