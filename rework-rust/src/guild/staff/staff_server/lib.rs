//! `/api/dashboard/guilds/{guild_id}/staff-server`: the server the staff
//! works on, linked to the community's, and which role of one stands for
//! which role of the other.
pub mod channels;
pub mod formulaires;
pub mod inherited_plan;
pub mod linked_servers;
pub mod links;
mod matching_roles;
pub mod new_link;
pub mod role_mappings;
pub mod role_sync;
mod routes;
mod shown_link;

pub use routes::routes;
use runique::{prelude::*, sea_orm::Condition};

use base_web::response::Failure;
use entities_team::staff_server_link as link;
use guild_core::{
    access::InGuild,
    features::{
        rights::Rights,
        sections::{self, Sections},
    },
};

/// The module, and its section.
const STAFF_SERVER: &str = "staff_server";

/// Refuses a server where the module is off and a member who may not change
/// the settings of the section.
async fn enter_to_configure(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(db, member, |rights| rights.can_configure).await
}

/// The same for a member who may not delete in the section.
async fn enter_to_remove(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(db, member, |rights| rights.can_delete).await
}

async fn enter(db: &ADb, member: &InGuild, needed: fn(Rights) -> bool) -> Result<(), Failure> {
    let rights = Sections::of(db, member, STAFF_SERVER)
        .await?
        .rights(STAFF_SERVER);
    if member.access.can_manage_settings() || needed(rights) {
        Ok(())
    } else {
        Err(sections::admins_only())
    }
}

/// Refuses a link that has neither end on the member's server: its
/// identifier alone would let the staff of another server decide here. Gives
/// the community's server, then its staff's.
async fn own_link(db: &ADb, guild_id: &str, link_id: &str) -> Result<(String, String), Failure> {
    let ends = ends_of(db, guild_id, link_id).await?;
    ends.ok_or_else(|| Failure::unknown("api.staff_link_not_found"))
}

/// [`own_link`], `None` for a link that isn't theirs.
pub async fn ends_of(
    db: &ADb,
    guild_id: &str,
    link_id: &str,
) -> Result<Option<(String, String)>, DbErr> {
    let ends = Condition::any()
        .add(link::Column::MainGuildId.eq(guild_id))
        .add(link::Column::StaffGuildId.eq(guild_id));
    link::Entity::find_by_id(link_id)
        .select_only()
        .columns([link::Column::MainGuildId, link::Column::StaffGuildId])
        .filter(ends)
        .into_tuple::<(String, String)>()
        .one(db)
        .await
}
