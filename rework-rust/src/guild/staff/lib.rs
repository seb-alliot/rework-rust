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

pub use guild_tutoring::by_owner;
pub use routes::routes;
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base_cache::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use entities_team::staff_role;
use guild_core::{access::InGuild, features::sections::Sections, journal};
use guild_staff_file::line_named;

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
    journal::note_by_hand(&engine.db, member, JOURNAL, action, details).await;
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

/// The Discord roles that open the dashboard: those of the staff and the
/// moderators'. A rule on another role would have no effect. `data_id` is the
/// server the data are under.
pub async fn dashboard_roles(
    db: &ADb,
    moderator_role: Option<String>,
    data_id: &str,
) -> Result<Vec<String>, DbErr> {
    let mut roles: Vec<String> = search!(staff_role::Entity =>
        GuildId eq data_id, Enabled eq true, DiscordRoleId not_null)
    .into_select()
    .select_only()
    .column(staff_role::Column::DiscordRoleId)
    .into_tuple()
    .all(db)
    .await?;
    roles.extend(moderator_role);
    let mut known = HashSet::new();
    roles.retain(|role| !role.is_empty() && known.insert(role.clone()));
    Ok(roles)
}
