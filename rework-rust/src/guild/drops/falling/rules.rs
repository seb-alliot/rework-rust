//! What a server asks of the members who pick up its drops.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::translation::Lang;

use super::{
    super::settings::{ClaimRules, of_server},
    claiming::Claimer,
    look::said,
};
use base_database::db::now;
use base_discord::server_content::server;
use entities_games::drop_claim;

/// Why the member can't pick up a drop there; `None` when they can. The limit of a day
/// counts what they got on the servers that share their data, `data_id`.
pub(super) async fn refusal(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    lang: Lang,
    member: &Claimer<'_>,
) -> Result<Option<String>, DbErr> {
    let Some(settings) = of_server(db, guild_id).await? else {
        return Ok(None);
    };
    let rules = settings.shown().drop_claim_rules;
    let now = now();

    if rules.daily_limit > 0 {
        let since = now - TimeDelta::hours(24);
        let picked_up = search!(
            drop_claim::Entity =>
                GuildId eq data_id, UserId eq member.user_id, CreatedAt gte since
        )
        .count(db)
        .await?;
        if picked_up >= rules.daily_limit.unsigned_abs() {
            let limit = rules.daily_limit.to_string();
            let told = said(lang, "drop_claim_daily_limit", &[("limit", &limit)]);
            return Ok(Some(told));
        }
    }
    // Someone Discord doesn't date isn't kept out.
    let is_too_new = member
        .joined_at
        .is_some_and(|joined| now - joined < TimeDelta::days(rules.min_member_days));
    if rules.min_member_days > 0 && is_too_new {
        let days = rules.min_member_days.to_string();
        let told = said(lang, "drop_claim_member_too_new", &[("days", &days)]);
        return Ok(Some(told));
    }
    let missing = missing_role(guild_id, &rules, member).await;
    Ok(missing.map(|role_id| {
        let role = format!("<@&{role_id}>");
        said(lang, "drop_claim_missing_role", &[("role", &role)])
    }))
}

/// The role asked for, when the member hasn't it. One deleted from the server is no longer
/// asked for; the roles unknown, it still is.
async fn missing_role<'a>(
    guild_id: &str,
    rules: &ClaimRules<'a>,
    member: &Claimer<'_>,
) -> Option<&'a str> {
    let role_id = rules.required_role_id?;
    if member.role_ids.iter().any(|held| held == role_id) {
        return None;
    }
    let server = server::server(guild_id).await.ok();
    let roles = server
        .as_deref()
        .and_then(Option::as_ref)
        .map(|server| &server.roles);
    let is_gone = roles
        .is_some_and(|roles| !roles.is_empty() && !roles.iter().any(|role| role.id == role_id));
    (!is_gone).then_some(role_id)
}
