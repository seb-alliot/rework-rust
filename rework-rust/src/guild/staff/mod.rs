//! `/api/dashboard/guilds/{guild_id}/staff`: the staff of a server, its
//! grades, its poles and who may see what.
//!
//! Every member of the dashboard reads the directory: the pages of meetings,
//! planning and tutoring show names from it. Writing a grade, a pole or a
//! member acts on Discord roles and stays with the bot.
pub mod api_keys;
pub mod calls;
pub mod clearance_levels;
pub mod list_panels;
pub mod meetings;
pub mod organisation_chart;
pub mod poles;
pub mod polls;
pub mod resignations;
pub mod roles;
pub mod settings;
pub mod tasks;

use runique::{prelude::*, utils::aliases::ADb};

use crate::{
    common::response::Failure,
    entities::{guild, staff_role},
    guild::{access::InGuild, features::sections::Sections},
};

/// The module of the directory.
const DIRECTORY: &str = "staff_directory";

/// Refuses a server where the directory is off.
async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    Sections::of(db, member, DIRECTORY).await.map(|_| ())
}

/// The Discord roles that open the dashboard: those of the staff and the
/// moderators'. A rule on another role would have no effect. `data_id` is the
/// server whose data `guild` uses.
pub async fn dashboard_roles(
    db: &ADb,
    guild: &guild::Model,
    data_id: &str,
) -> Result<Vec<String>, DbErr> {
    let mut roles: Vec<String> = staff_role::Entity::find()
        .select_only()
        .column(staff_role::Column::DiscordRoleId)
        .filter(staff_role::Column::GuildId.eq(data_id))
        .filter(staff_role::Column::Enabled.eq(true))
        .filter(staff_role::Column::DiscordRoleId.is_not_null())
        .into_tuple()
        .all(db)
        .await?;
    roles.extend(guild.moderator_role_id.clone());
    let mut known = HashSet::new();
    roles.retain(|role| !role.is_empty() && known.insert(role.clone()));
    Ok(roles)
}
