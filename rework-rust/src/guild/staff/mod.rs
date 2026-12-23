//! `/api/dashboard/guilds/{guild_id}/staff`: the staff of a server, its
//! grades, its poles and who may see what.
//!
//! Every member of the dashboard reads the directory: the pages of meetings,
//! planning and tutoring show names from it. Writing a grade, a pole or a
//! member acts on Discord roles and stays with the bot.
pub mod activity_alerts;
pub mod api_keys;
pub mod call_rights;
pub mod calls;
pub mod clearance_levels;
pub mod evaluations;
mod grades_from_discord;
pub mod list_panels;
pub mod manager_notes;
pub mod meetings;
pub mod member_sheet;
pub mod members;
pub mod organisation_chart;
pub mod organisation_schema;
pub mod poles;
pub mod polls;
pub mod resignations;
pub mod roles;
pub mod separators;
pub mod settings;
pub mod tasks;
pub mod warnings;
pub mod weekly_scorecard;

use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::Condition;

use crate::{
    common::response::Failure,
    entities::{guild, staff_member, staff_role},
    guild::{access::InGuild, features::sections::Sections},
};

/// The module of the directory.
const DIRECTORY: &str = "staff_directory";

/// Refuses a server where the directory is off.
async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    Sections::of(db, member, DIRECTORY).await.map(|_| ())
}

/// What the bot answers to who may not read a part of the staff: the code of
/// a closed section, without naming which.
fn section_closed() -> Failure {
    let why = json!({ "error": t("api.section_closed"), "code": "feature_denied" });
    Failure::Refused(StatusCode::FORBIDDEN, why)
}

/// The line of the staff `named` points at, by its own identifier or by the
/// Discord account of the member; the oldest one where an old database kept
/// two. `None` for someone who isn't in the staff.
async fn line_named(db: &ADb, data_id: &str, named: &str) -> Result<Option<String>, DbErr> {
    let pointed_at = Condition::any()
        .add(staff_member::Column::Id.eq(named))
        .add(staff_member::Column::UserId.eq(named));
    staff_member::Entity::find()
        .select_only()
        .column(staff_member::Column::Id)
        .filter(staff_member::Column::GuildId.eq(data_id))
        .filter(pointed_at)
        .order_by_asc(staff_member::Column::CreatedAt)
        .into_tuple::<String>()
        .one(db)
        .await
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
