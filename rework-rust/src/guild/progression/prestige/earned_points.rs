//! The points a member earns by being active: a share of the XP they were really given, more
//! with their days in a row and during an event, up to what the server allows in a day.
use runique::{
    prelude::*,
    sea_orm::{DatabaseTransaction, TransactionTrait},
};

use super::{
    ladder,
    member_points::{Movement, follow, move_points},
    running_event,
    streak::{self, Streak},
};
use base_database::{db::now, ranked_settings};
use base_writing::format::day_key;
use entities_progression::{
    ranked_config,
    ranked_member::{ActiveModel, Column, Entity, Model},
};
use guild_core::network::data_server_of;

/// What the member did.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Written,
    Voice,
}

impl Activity {
    /// As the log of the points names it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Written => "text",
            Self::Voice => "voice",
        }
    }
}

/// What the points come from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Activity(Activity),
    Reaction,
}

impl Source {
    /// As the log of the points names it.
    fn name(self) -> &'static str {
        match self {
            Self::Activity(activity) => activity.name(),
            Self::Reaction => "reaction",
        }
    }
}

/// Credits what `xp` is worth. Nothing on a server without a ranking.
pub async fn credit(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    xp: i64,
    activity: Activity,
) -> Result<(), DbErr> {
    if xp <= 0 {
        return Ok(());
    }
    let Some(earner) = Earner::of(engine, guild_id, user_id).await? else {
        return Ok(());
    };
    let rate = earner.settings.rp_per_xp;
    if rate <= 0.0 {
        return Ok(());
    }
    // At least one: a member who gains XP must see their points move.
    let points = f64::max(1.0, (xp as f64 * rate).floor());
    earner.earn(points, Source::Activity(activity)).await
}

/// Credits a reaction, up to as many a day as the server rewards.
pub async fn credit_reaction(engine: &AEngine, guild_id: &str, user_id: &str) -> Result<(), DbErr> {
    let Some(earner) = Earner::of(engine, guild_id, user_id).await? else {
        return Ok(());
    };
    let points = earner.settings.reaction_rp;
    if points <= 0 {
        return Ok(());
    }
    earner.earn(f64::from(points), Source::Reaction).await
}

/// A member of a server that has a ranking.
struct Earner<'a> {
    engine: &'a AEngine,
    guild_id: &'a str,
    user_id: &'a str,
    data_id: String,
    settings: ranked_config::Model,
}

impl<'a> Earner<'a> {
    async fn of(
        engine: &'a AEngine,
        guild_id: &'a str,
        user_id: &'a str,
    ) -> Result<Option<Self>, DbErr> {
        let data_id = data_server_of(&engine.db, guild_id, Entity).await;
        let settings = ranked_settings::settings(&engine.db, &data_id).await?;
        let settings = settings.filter(|settings| settings.enabled);
        Ok(settings.map(|settings| Self {
            engine,
            guild_id,
            user_id,
            data_id,
            settings,
        }))
    }

    /// Gives `points`, and what the streak and the event add to them.
    async fn earn(&self, points: f64, source: Source) -> Result<(), DbErr> {
        let Self {
            engine,
            guild_id,
            user_id,
            ref data_id,
            ref settings,
        } = *self;
        let db = &engine.db;
        let bonus = running_event::bonus(engine, guild_id, data_id, source).await;
        let by_event = bonus.as_ref().map_or(1.0, |bonus| bonus.multiplier);

        let tiers = ladder::in_force(Some(settings));
        let transaction = db.begin().await?;
        let Some(mut member) = held(&transaction, data_id, user_id).await? else {
            return Ok(());
        };
        if source == Source::Reaction {
            let cap = settings.reaction_daily_cap;
            if !is_reaction_rewarded(&transaction, &mut member, cap).await? {
                return Ok(());
            }
        }
        let days = streak_days(&transaction, &member, settings).await?;
        let by_streak = streak::multiplier(days, settings);
        let points = (points * by_streak * by_event).floor() as i64;
        let points = allowed_today(&transaction, &member, points, settings.daily_rp_cap).await?;
        let movement = Movement {
            delta: points,
            source: source.name(),
            detail: bonus.as_ref().map(|bonus| bonus.event_id.as_str()),
        };
        let moved = move_points(&transaction, data_id, user_id, movement, &tiers).await?;
        // The day counts in the streak, even when no point is left to give.
        transaction.commit().await?;

        let Some(moved) = moved else {
            return Ok(());
        };
        follow(db, guild_id, user_id, &moved, settings).await;
        if let Some(bonus) = bonus.filter(|bonus| bonus.multiplier > 1.0) {
            let counted = running_event::count_bonus(engine, &bonus, user_id, points).await;
            // The points are given all the same.
            if let Err(error) = counted {
                tracing::warn!(%error, guild_id, user_id, "bonus d'événement non compté");
            }
        }
        Ok(())
    }
}

/// Counts one more reaction today, unless the member already had the `cap` rewarded ones;
/// 0 rewards them all.
async fn is_reaction_rewarded(
    transaction: &DatabaseTransaction,
    member: &mut Model,
    cap: i32,
) -> Result<bool, DbErr> {
    if cap <= 0 {
        return Ok(true);
    }
    let today = day_key(Utc::now().date_naive());
    if member.daily_rp_date.as_deref() != Some(today.as_str()) {
        member.daily_rp = 0;
        member.daily_reactions = 0;
        member.daily_rp_date = Some(today);
    }
    if member.daily_reactions >= cap {
        return Ok(false);
    }
    member.daily_reactions += 1;
    let change = ActiveModel {
        daily_rp: Set(member.daily_rp),
        daily_reactions: Set(member.daily_reactions),
        daily_rp_date: Set(member.daily_rp_date.clone()),
        updated_at: Set(now()),
        ..Default::default()
    };
    write(transaction, member, change).await?;
    Ok(true)
}

/// The line of the member, created when they have none, held until the transaction ends.
async fn held(
    transaction: &DatabaseTransaction,
    data_id: &str,
    user_id: &str,
) -> Result<Option<Model>, DbErr> {
    let line = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.to_string()),
        updated_at: Set(now()),
        ..Default::default()
    };
    Entity::insert(line)
        .on_conflict_do_nothing_on([Column::GuildId, Column::UserId])
        .exec_without_returning(transaction)
        .await?;
    search!(Entity => GuildId eq data_id, UserId eq user_id)
        .into_select()
        .lock_exclusive()
        .one(transaction)
        .await
}

/// The days in a row of the member, today included, written the first time of the day.
async fn streak_days(
    transaction: &DatabaseTransaction,
    member: &Model,
    settings: &ranked_config::Model,
) -> Result<i32, DbErr> {
    if !settings.streak_enabled {
        return Ok(0);
    }
    let today = Utc::now().date_naive();
    let Some(streak) = Streak::moved_on(member, today, settings.streak_grace_days) else {
        return Ok(member.streak_days);
    };
    let days = streak.days;
    let change = ActiveModel {
        streak_days: Set(days),
        best_streak: Set(streak.best),
        last_active_date: Set(Some(streak.last_active)),
        streak_freezes: Set(streak.freezes),
        updated_at: Set(now()),
        ..Default::default()
    };
    write(transaction, member, change).await?;
    Ok(days)
}

/// What is left to give of `points` today, counted as given.
async fn allowed_today(
    transaction: &DatabaseTransaction,
    member: &Model,
    points: i64,
    cap: i32,
) -> Result<i64, DbErr> {
    if cap <= 0 {
        return Ok(points);
    }
    let today = day_key(Utc::now().date_naive());
    let is_today = member.daily_rp_date.as_deref() == Some(today.as_str());
    let earned = if is_today { member.daily_rp } else { 0 };
    let left = i64::from(Ord::max(0, cap.saturating_sub(earned)));
    let allowed = Ord::min(points, left);
    if allowed <= 0 {
        return Ok(0);
    }
    let change = ActiveModel {
        // Under the cap, an i32.
        daily_rp: Set(earned.saturating_add(allowed as i32)),
        daily_rp_date: Set(Some(today)),
        // The reactions are counted by the same day.
        daily_reactions: if is_today { NotSet } else { Set(0) },
        updated_at: Set(now()),
        ..Default::default()
    };
    write(transaction, member, change).await?;
    Ok(allowed)
}

async fn write(
    transaction: &DatabaseTransaction,
    member: &Model,
    change: ActiveModel,
) -> Result<(), DbErr> {
    Entity::update_many()
        .set(change)
        .filter(Column::Id.eq(member.id.as_str()))
        .exec(transaction)
        .await?;
    Ok(())
}
