//! The coins and the experience that being active gives to the character of a member
//! (`handleUserActivity`), on the servers that opened their economy.
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use super::{chance, cooldowns::Cooldowns};
use base_database::{data_server::data_server_of, db::read_column};
use entities_games::economy_config::{Column, Entity};
use guild_prestige::earned_points::Activity;
use guild_progression::{
    characters, coins,
    daily_gains::{self, Gained},
};

static WAITS: LazyLock<Cooldowns> = LazyLock::new(Cooldowns::default);

struct Reward {
    wait: Duration,
    fewest_coins: i64,
    most_coins: i64,
    xp: i64,
}

const OF_A_MESSAGE: Reward = Reward {
    wait: Duration::from_secs(60),
    fewest_coins: 1,
    most_coins: 4,
    xp: 2,
};
const OF_VOICE: Reward = Reward {
    wait: Duration::from_secs(120),
    fewest_coins: 3,
    most_coins: 10,
    xp: 5,
};

fn key(guild_id: &str, user_id: &str, activity: Activity) -> String {
    format!("{guild_id}:{user_id}:{}", activity.name())
}

pub fn are_due(guild_id: &str, user_id: &str, activity: Activity) -> bool {
    WAITS.is_over(&key(guild_id, user_id, activity))
}

/// A failure is only logged: the XP is given all the same.
pub async fn give(engine: &AEngine, guild_id: &str, user_id: &str, activity: Activity) {
    if let Err(error) = try_to_give(&engine.db, guild_id, user_id, activity).await {
        tracing::warn!(%error, guild_id, user_id, "pièces d'activité non données");
    }
}

async fn try_to_give(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    activity: Activity,
) -> Result<(), DbErr> {
    if !are_due(guild_id, user_id, activity) {
        return Ok(());
    }
    let settings_id = data_server_of(db, guild_id, Entity).await;
    let owner = (Column::GuildId, settings_id.as_str());
    let is_open = read_column::<Entity, bool>(db, Column::Enabled, owner).await?;
    let reward = match activity {
        Activity::Written => OF_A_MESSAGE,
        Activity::Voice => OF_VOICE,
    };
    let key = key(guild_id, user_id, activity);
    if is_open != Some(true) || !WAITS.begin(&key, reward.wait) {
        return Ok(());
    }

    let coins = chance::between(reward.fewest_coins, reward.most_coins);
    let data_id = coins::server_of(db, guild_id).await;
    let transaction = db.begin().await?;
    characters::earn(&transaction, &data_id, user_id, coins, reward.xp).await?;
    transaction.commit().await?;
    let gained = Gained {
        coins,
        ..Gained::default()
    };
    daily_gains::count(db, guild_id, user_id, gained).await;
    Ok(())
}
