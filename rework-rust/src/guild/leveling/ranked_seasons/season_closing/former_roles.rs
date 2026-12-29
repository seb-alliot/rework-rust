//! The roles the past seasons gave, taken back as this one ends. What can't be taken goes
//! to the log: the season is over by now.
use runique::{prelude::*, utils::aliases::ADb};

use super::planned::{self, Planned, RoleStatus};
use base_cache::wellbeing_team;
use base_discord::{DiscordError, members::roles};
use entities_progression::{leveling_season as season, leveling_season::SeasonStatus};
use guild_core::language;

/// The role of the first one has a single holder: the others give it back.
pub(super) async fn release_top_role(db: &ADb, guild_id: &str, role_id: &str, winner: &str) {
    let holders = match wellbeing_team::role_holders(guild_id, &[role_id.to_string()]).await {
        Ok(holders) => holders,
        Err(error) => {
            tracing::warn!(%error, guild_id, role_id, "porteurs du rôle du premier illisibles");
            return;
        }
    };
    let lang = language::spoken_on(db, guild_id).await;
    let reason = lang.get("bot.x9_season_release_top_reason");
    for (user_id, _) in holders.iter().filter(|(user_id, _)| user_id != winner) {
        take(guild_id, user_id, role_id, &reason).await;
    }
}

/// The roles the season before gave until the end of this one, but to who earns them
/// again.
pub(super) async fn take_back(db: &ADb, guild_id: &str, ended: &season::Model, plan: &[Planned]) {
    let before = search!(season::Entity => GuildId eq ended.guild_id.as_str(),
        Status eq SeasonStatus::Ended, Number lt ended.number, desc Number)
    .first(db)
    .await;
    let before = match before {
        Ok(Some(before)) => before,
        Ok(None) => return,
        Err(error) => {
            tracing::error!(%error, guild_id, "saison précédente illisible, rôles non repris");
            return;
        }
    };
    let given = planned::outcomes(before.granted_rewards.as_ref());
    let mut kept: HashSet<(&str, &str)> = plan
        .iter()
        .filter_map(|gift| Some((gift.user_id.as_str(), gift.role_id.as_deref()?)))
        .collect();
    let lang = language::spoken_on(db, guild_id).await;
    let reason = lang.get("bot.x9_season_takeback_reason");
    let given = given
        .iter()
        .filter(|outcome| outcome.rotate && outcome.role_status == Some(RoleStatus::Given));
    for outcome in given {
        let Some(role_id) = outcome.role_id.as_deref() else {
            continue;
        };
        // One given twice is taken once.
        if kept.insert((outcome.user_id.as_str(), role_id)) {
            take(guild_id, &outcome.user_id, role_id, &reason).await;
        }
    }
}

/// Nothing happens to who left or doesn't have it.
async fn take(guild_id: &str, user_id: &str, role_id: &str, reason: &str) {
    match roles::take(guild_id, user_id, role_id, reason).await {
        Ok(()) | Err(DiscordError::Refused(404)) => {}
        Err(error) => {
            tracing::warn!(%error, guild_id, user_id, role_id, "rôle de saison non repris");
        }
    }
}
