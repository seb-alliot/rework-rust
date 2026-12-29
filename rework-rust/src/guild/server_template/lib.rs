//! Laying a server out from the dashboard: its channels, its roles and its modules, all
//! at once or one screen of the setup at a time.
// Bot: serverTemplateService.ts, onboardingProvisioningService.ts, memberAccessService.ts.
mod apply;
pub mod known_ids;
mod laying;
mod matches;
mod member_access;
mod new_channel;
mod new_roles;
mod plan;
mod reading;
mod routes;
mod turn;

pub use apply::lay_out;
pub use new_channel::{NewChannel, make as make_channel};
pub use new_roles::{NewRole, NewRoles, make as make_roles};
pub use reading::plan_for;
pub use routes::routes;
use runique::{
    prelude::*,
    translation::{Lang, t, tf},
};

use base_discord::rights::reach::BotReach;
use base_web::response::Failure;
use guild_core::access::InGuild;

fn refused(status: StatusCode, key: &str) -> Failure {
    Failure::refused(status, &t(key))
}

fn check_admin(member: &InGuild) -> Result<(), Failure> {
    if member.access.can_manage_settings() {
        Ok(())
    } else {
        let why = "api.server_template_admins_only";
        Err(refused(StatusCode::FORBIDDEN, why))
    }
}

fn discord_server_not_found() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.discord_server_not_found")
}

/// The names of the permissions the bot lacks among those `needed`.
fn missing_permissions(reach: &BotReach, needed: &[(u128, &str)]) -> Vec<String> {
    let missing = needed.iter().filter(|(needed, _)| !reach.has(*needed));
    missing.map(|(_, name)| t(name).into_owned()).collect()
}

/// Refuses when the bot lacks one, before anything is half made.
async fn check_permissions(guild_id: &str, needed: &[(u128, &str)]) -> Result<BotReach, Failure> {
    let reach = BotReach::on(guild_id).await?;
    let missing = missing_permissions(&reach, needed);
    if missing.is_empty() {
        return Ok(reach);
    }
    let why = tf("api.server_template_no_permission", &[missing.join(", ")]);
    Err(Failure::refused(StatusCode::BAD_REQUEST, &why))
}

/// What Discord's own journal says of what is made.
fn reason_of(member: &InGuild, lang: Lang) -> String {
    let session = &member.session;
    let by = format!("{} ({})", session.username, session.user_id);
    let reason = lang.get("bot.setup_reason_template");
    reason.replace("{user}", &by)
}

/// What a failure tells the staff.
fn told(failure: Failure) -> String {
    let unexpected = || t("api.unexpected_error").into_owned();
    failure.said().unwrap_or_else(unexpected)
}
