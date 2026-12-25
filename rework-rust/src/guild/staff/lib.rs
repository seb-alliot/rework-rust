//! `/api/dashboard/guilds/{guild_id}/staff`: the staff of a server, its
//! grades, its poles and who may see what.
//!
//! Every member of the dashboard reads the directory: the pages of meetings,
//! planning and tutoring show names from it. Writing a pole or a member acts on
//! Discord roles and stays with the bot. Every write is for administrators.
pub mod agenda;
pub mod discipline;
pub mod evaluation;
pub mod formulaires;
pub mod organisation;
mod routes;
pub mod settings;
pub mod team;

pub use routes::routes;
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::Condition;

use base::{cache::shared_with_bot::forget_server_at_once, common::web::response::Failure};
use entities_servers::guild;
use entities_team::{staff_member, staff_role};
use guild_core::{access::InGuild, features::sections::Sections, journal};

const JOURNAL: &str = "Staff Management";
/// The module of the directory.
const DIRECTORY: &str = "staff_directory";

/// Refuses a server where the directory is off.
async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    Sections::of(db, member, DIRECTORY).await.map(|_| ())
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

/// What follows a write about the staff: its line in the journal, and the bot
/// reading the server again.
async fn record_write(engine: &AEngine, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: JOURNAL,
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(&engine.db, member, entry).await;
    forget_server_at_once(engine, &member.guild_id).await;
}

/// Whether an address names a Discord account: the bot answers those of
/// `/staff/{staff_user_id}/…` for digits only.
fn account_in(staff_user_id: &str) -> Result<&str, Failure> {
    let is_account =
        !staff_user_id.is_empty() && staff_user_id.bytes().all(|byte| byte.is_ascii_digit());
    if is_account {
        Ok(staff_user_id)
    } else {
        Err(refused(StatusCode::NOT_FOUND, "api.route_not_found"))
    }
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
