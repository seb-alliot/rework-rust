//! The reward of who takes part in the life of a site, once their action is
//! written: the answer doesn't wait for it.
use runique::chrono::Utc;
use runique::chrono_tz::Europe::Paris;
use runique::prelude::{serde_json::Value, *};
use runique::sea_orm::sea_query::OnConflict;

use base_database::{
    data_server::data_server,
    db::{now, short_id},
};
use base_scheduling::{background::run_in_background, calendar::instant_of};
use entities_websites::{
    community_site as site,
    site_reward_log::{self as reward, SiteRewardKind},
};
use guild_progression::{
    is_running,
    member_gains::{self, Gains},
};

/// For a comment, a message of the forum.
const FOR_TAKING_PART: Gains = Gains { xp: 3, coins: 5 };
const REWARDED_A_DAY: u64 = 10;

/// Rewards who took part in the life of the site, once for each `earned_by`.
pub(crate) fn reward_participation(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    earned_by: String,
) {
    let engine = engine.clone();
    let (guild_id, user_id) = (guild_id.to_string(), user_id.to_string());
    run_in_background("récompense de participation", async move {
        reward_once(&engine, &guild_id, &user_id, &earned_by).await
    });
}

async fn reward_once(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    earned_by: &str,
) -> Result<(), DbErr> {
    let db = &engine.db;
    let rewards = search!(site::Entity => GuildId eq guild_id)
        .into_select()
        .select_only()
        .column(site::Column::Rewards)
        .into_tuple::<Value>()
        .one(db)
        .await?;
    if rewards.is_none_or(|rewards| rewards["enabled"] == Value::Bool(false)) {
        return Ok(());
    }
    let (has_coins, has_xp) = tokio::try_join!(
        is_running(db, guild_id, "economy"),
        is_running(db, guild_id, "leveling"),
    )?;
    let gains = Gains {
        xp: if has_xp { FOR_TAKING_PART.xp } else { 0 },
        coins: if has_coins { FOR_TAKING_PART.coins } else { 0 },
    };
    if gains.xp == 0 && gains.coins == 0 {
        return Ok(());
    }

    let data_id = data_server(db, guild_id).await;
    let midnight = instant_of(Paris, Utc::now().with_timezone(&Paris).date_naive(), 0);
    let today = search!(reward::Entity =>
        GuildId eq data_id.as_str(),
        UserId eq user_id,
        Kind eq SiteRewardKind::Participation,
        CreatedAt gte midnight)
    .count(db)
    .await?;
    if today >= REWARDED_A_DAY {
        return Ok(());
    }
    // Written before it is given: the same action never pays twice.
    let written = reward::Entity::insert(reward::ActiveModel {
        id: Set(short_id()),
        guild_id: Set(data_id),
        user_id: Set(user_id.to_string()),
        kind: Set(SiteRewardKind::Participation),
        ref_key: Set(earned_by.to_string()),
        coins: Set(i32::try_from(gains.coins).unwrap_or_default()),
        xp: Set(i32::try_from(gains.xp).unwrap_or_default()),
        created_at: Set(now()),
        ..Default::default()
    })
    .on_conflict(
        OnConflict::columns([
            reward::Column::GuildId,
            reward::Column::UserId,
            reward::Column::RefKey,
        ])
        .do_nothing()
        .to_owned(),
    )
    .exec_without_returning(db)
    .await?;
    if written > 0 {
        member_gains::give(engine, guild_id, user_id, gains, None).await;
    }
    Ok(())
}
