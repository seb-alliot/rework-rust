//! What a member alone did for a quest, and what it pays them.
//!
//! Their line is held while it moves and is paid in the same transaction: two
//! actions at once both count, and a quest reached by both pays once.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};

use super::{Action, Counted, Objective, PAID, Quest, free_rewards, teams, track, window_of};
use crate::{
    as_column, characters,
    clans::contributions::source,
    daily_gains::{self, Gained},
    is_running,
};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use entities_games::rpg_quest_progress::{ActiveModel, Column, Entity, Model};

const ECONOMY: &str = "economy";
const UNDER_WAY: &str = "IN_PROGRESS";
/// Reached, and not paid yet: the quest was paid less than a day ago.
const REACHED: &str = "COMPLETED";
/// A quest that doesn't repeat pays once a day, however short its window.
const BETWEEN_TWO_PAYMENTS: TimeDelta = TimeDelta::hours(24);

/// The line of the member for this window, created when it is their first
/// action, and held until the transaction ends. `team` is empty for a quest of
/// their own.
pub(super) async fn held(
    transaction: &DatabaseTransaction,
    counted: &Counted<'_>,
    quest: &Quest,
    team: &str,
) -> Result<Model, DbErr> {
    let window = window_of(quest);
    let row = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(quest.guild_id.clone()),
        quest_id: Set(quest.id.clone()),
        user_id: Set(counted.user_id.to_string()),
        window_key: Set(window.clone()),
        team_key: Set(team.to_string()),
        target: Set(quest.target),
        updated_at: Set(now()),
        ..Default::default()
    };
    Entity::insert_many([row])
        .on_conflict_do_nothing_on([
            Column::QuestId,
            Column::UserId,
            Column::WindowKey,
            Column::TeamKey,
        ])
        .exec_without_returning(transaction)
        .await?;
    search!(Entity =>
        QuestId eq quest.id.as_str(), UserId eq counted.user_id,
        WindowKey eq window.as_str(), TeamKey eq team)
    .into_select()
    .lock_exclusive()
    .one(transaction)
    .await?
    .ok_or_else(|| DbErr::RecordNotFound("quest progress".to_string()))
}

/// What the line holds once the action is counted.
pub(super) fn reached(counted: &Counted<'_>, line: &Model) -> i64 {
    let held = i64::from(line.current);
    if counted.is_standing {
        Ord::max(held, counted.amount)
    } else {
        held + counted.amount
    }
}

pub(super) async fn save(
    transaction: &DatabaseTransaction,
    line: &Model,
    changes: ActiveModel,
) -> Result<(), DbErr> {
    Entity::update_many()
        .set(ActiveModel {
            updated_at: Set(now()),
            ..changes
        })
        .filter(Column::Id.eq(line.id.as_str()))
        .exec(transaction)
        .await?;
    Ok(())
}

/// Counts the action for a quest of the member's own, and pays it when it is
/// reached.
pub(super) async fn advance(counted: &Counted<'_>, quest: &Quest) -> Result<(), DbErr> {
    let db = &counted.engine.db;
    let pays_coins = quest.reward_coins > 0 && is_running(db, counted.guild_id, ECONOMY).await?;
    let coins = if pays_coins {
        i64::from(quest.reward_coins)
    } else {
        0
    };

    let transaction = db.begin().await?;
    let line = held(&transaction, counted, quest, "").await?;
    if !quest.repeatable && line.status == PAID {
        return Ok(());
    }
    let target = i64::from(quest.target);
    let total = reached(counted, &line);
    let is_reached = total >= target;
    let is_paid =
        is_reached && (quest.repeatable || !was_paid_today(&transaction, counted, quest).await?);

    let at = now();
    let changes = match (is_reached, is_paid) {
        (false, _) => ActiveModel {
            current: Set(as_column(total)),
            status: Set(UNDER_WAY.to_string()),
            completed_at: Set(None),
            ..Default::default()
        },
        (true, false) => ActiveModel {
            current: Set(quest.target),
            status: Set(REACHED.to_string()),
            completed_at: Set(line.completed_at.or(Some(at))),
            ..Default::default()
        },
        // It starts again at once, with what the action brought over the
        // target.
        (true, true) if quest.repeatable => ActiveModel {
            current: Set(as_column(Ord::min(total - target, target))),
            status: Set(UNDER_WAY.to_string()),
            completed_at: Set(None),
            claimed_at: Set(Some(at)),
            completions: Set(line.completions + 1),
            ..Default::default()
        },
        (true, true) => ActiveModel {
            current: Set(quest.target),
            status: Set(PAID.to_string()),
            completed_at: Set(line.completed_at.or(Some(at))),
            claimed_at: Set(Some(at)),
            completions: Set(line.completions + 1),
            ..Default::default()
        },
    };
    save(&transaction, &line, changes).await?;
    if is_paid && (coins > 0 || quest.reward_xp > 0) {
        let xp = i64::from(quest.reward_xp);
        characters::earn(&transaction, counted.data_id, counted.user_id, coins, xp).await?;
    }
    transaction.commit().await?;
    if is_paid {
        follow_payment(counted, quest, coins).await;
    }
    Ok(())
}

async fn was_paid_today(
    transaction: &DatabaseTransaction,
    counted: &Counted<'_>,
    quest: &Quest,
) -> Result<bool, DbErr> {
    let since = now() - BETWEEN_TWO_PAYMENTS;
    let paid = search!(Entity =>
        QuestId eq quest.id.as_str(), UserId eq counted.user_id, ClaimedAt gt since)
    .into_select()
    .select_only()
    .column(Column::Id)
    .into_tuple::<String>()
    .one(transaction)
    .await?;
    Ok(paid.is_some())
}

/// The other rewards of a quest paid, once its payment is saved.
async fn follow_payment(counted: &Counted<'_>, quest: &Quest, coins: i64) {
    let Counted {
        engine,
        guild_id,
        user_id,
        ..
    } = *counted;
    let gained = Gained {
        coins,
        ..Gained::default()
    };
    daily_gains::count(&engine.db, guild_id, user_id, gained).await;
    free_rewards::give(counted, quest, user_id, counted.channel_id).await;
    let completed = BusinessEvent::QuestCompleted {
        user_id: user_id.to_string(),
        quest_id: quest.id.clone(),
        name: quest.name.clone(),
        coins,
        xp: i64::from(quest.reward_xp),
    };
    announce(guild_id, &completed);
    count_completed(counted, quest, user_id).await;
    let points = i64::from(quest.reward_clan_points);
    teams::award(engine, guild_id, user_id, points, source::RPG_QUEST).await;
}

/// A quest paid counts for those that ask to complete some. These don't count
/// themselves, or it would never end.
pub(super) async fn count_completed(counted: &Counted<'_>, quest: &Quest, user_id: &str) {
    if quest.objective == Objective::QuestsCompleted {
        return;
    }
    track(
        counted.engine,
        counted.guild_id,
        user_id,
        Objective::QuestsCompleted,
        1,
        Action::default(),
    )
    .await;
}
