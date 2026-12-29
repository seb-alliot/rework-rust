//! The free trial: once for each account, and once for each server.
use runique::{prelude::*, utils::aliases::ADb};

use super::offers::TRIAL_DAYS;
use entities_kotbo_admin::billing_trial as trial;

#[derive(Serialize)]
pub struct Trial {
    available: bool,
    /// Told even when the trial isn't offered: the page explains it.
    days: i64,
    /// Why it isn't offered.
    reason: Option<&'static str>,
}

/// Whether `user_id` may open the trial of the server, for the plan on sale. The row
/// written before paying settles it: this only draws the page.
pub async fn offered(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    has_subscription: bool,
) -> Result<Trial, DbErr> {
    let reason = if has_subscription {
        Some("guild_has_subscription")
    } else {
        let used_by: Vec<String> = search!(trial::Entity =>
            or(DiscordUserId eq user_id, GuildId eq guild_id))
        .into_select()
        .select_only()
        .column(trial::Column::DiscordUserId)
        .into_tuple()
        .all(db)
        .await?;
        if used_by.iter().any(|account| account == user_id) {
            Some("already_used_by_user")
        } else {
            (!used_by.is_empty()).then_some("already_used_by_guild")
        }
    };
    Ok(Trial {
        available: reason.is_none(),
        days: TRIAL_DAYS,
        reason,
    })
}
