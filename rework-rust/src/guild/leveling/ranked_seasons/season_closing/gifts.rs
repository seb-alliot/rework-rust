//! Giving the rewards of a season: the coins in one go, then each role.
use runique::prelude::*;

use super::planned::{CoinsStatus, Outcome, Planned, RoleStatus};
use base_discord::{DiscordError, members::roles, rights::reach::BotReach};
use guild_core::{language, network::data_server};
use guild_progression::{
    coins,
    daily_gains::{self, Gained},
    is_running,
};

const ECONOMY: &str = "economy";

/// Gives each part of the plan, and says what was really given.
pub(super) async fn give(engine: &AEngine, guild_id: &str, plan: &[Planned]) -> Vec<Outcome> {
    if plan.is_empty() {
        return Vec::new();
    }
    let of_coins = give_coins(engine, guild_id, plan).await;
    let wanted: Vec<&str> = plan
        .iter()
        .filter_map(|gift| gift.role_id.as_deref())
        .collect();
    let reach = if wanted.is_empty() {
        None
    } else {
        BotReach::with_roles(guild_id, &wanted)
            .await
            .inspect_err(|error| {
                tracing::warn!(%error, guild_id, "serveur illisible, rôles de saison non donnés");
            })
            .ok()
    };
    let lang = language::spoken_on(&engine.db, guild_id).await;
    let reason = lang.get("bot.x9_season_reward_reason");

    let mut outcomes = Vec::with_capacity(plan.len());
    for gift in plan {
        let role_status = match (gift.role_id.as_deref(), &reach) {
            (None, _) => None,
            (Some(_), None) => Some(RoleStatus::Failed),
            (Some(role_id), Some(reach)) if !reach.may_give(role_id) => Some(RoleStatus::Blocked),
            (Some(role_id), Some(_)) => {
                Some(give_role(guild_id, &gift.user_id, role_id, &reason).await)
            }
        };
        outcomes.push(Outcome {
            user_id: gift.user_id.clone(),
            rank: gift.rank,
            role_id: gift.role_id.clone(),
            coins: gift.coins,
            role_status,
            coins_status: (gift.coins > 0).then_some(of_coins),
            rotate: gift.is_taken_back,
            tier_xp: gift.tier_xp,
        });
    }
    outcomes
}

/// The coins belong to the economy: without it, only the roles are given.
async fn give_coins(engine: &AEngine, guild_id: &str, plan: &[Planned]) -> CoinsStatus {
    let db = &engine.db;
    let given = async {
        if !is_running(db, guild_id, ECONOMY).await? {
            return Ok(CoinsStatus::EconomyOff);
        }
        let data_id = data_server(db, guild_id).await;
        let gifts: Vec<(&str, i64)> = plan
            .iter()
            .map(|gift| (gift.user_id.as_str(), gift.coins))
            .collect();
        coins::give_several(db, &data_id, &gifts).await?;
        let gains: Vec<(&str, Gained)> = gifts
            .into_iter()
            .map(|(user_id, coins)| {
                let gained = Gained {
                    coins,
                    ..Gained::default()
                };
                (user_id, gained)
            })
            .collect();
        daily_gains::count_several(db, &data_id, &gains).await;
        Ok::<_, DbErr>(CoinsStatus::Given)
    };
    given.await.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "pièces de saison non versées");
        CoinsStatus::Failed
    })
}

async fn give_role(guild_id: &str, user_id: &str, role_id: &str, reason: &str) -> RoleStatus {
    match roles::give(guild_id, user_id, role_id, reason).await {
        Ok(()) => RoleStatus::Given,
        Err(DiscordError::Refused(404)) => RoleStatus::MemberLeft,
        Err(error) => {
            tracing::warn!(%error, guild_id, user_id, role_id, "rôle de saison non donné");
            RoleStatus::Failed
        }
    }
}
