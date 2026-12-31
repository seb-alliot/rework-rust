//! What a team did together for a quest. It is paid once, to those who took
//! part, and what each did stays with the team they were in then.
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;
use sea_query::{ExprTrait, OnConflict};

use super::{
    Counted, Quest, free_rewards,
    member_progress::{self, count_completed, held, reached},
    teams::{self, PaidTogether, Team},
    window_of,
};
use crate::{
    as_column, characters,
    clans::{contributions::source, member_points::Award},
    daily_gains::{self, Gained},
};
use base_database::db::now;
use entities_games::{
    rpg_quest_progress as part,
    rpg_quest_team_progress::{ActiveModel, Column, Entity},
};

/// What each member of a team did, and what they get for it.
struct Share {
    user_id: String,
    coins: i64,
    xp: i64,
    points: i64,
}

/// Counts the action for the team, and pays it when the quest is reached.
pub(super) async fn advance(
    counted: &Counted<'_>,
    quest: &Quest,
    team: &Team,
) -> Result<(), DbErr> {
    let db = &counted.engine.db;
    let transaction = db.begin().await?;
    let line = held(&transaction, counted, quest, &team.key).await?;
    // Not held to the target: what each really did decides of their share.
    let changes = part::ActiveModel {
        current: Set(as_column(reached(counted, &line))),
        ..Default::default()
    };
    member_progress::save(&transaction, &line, changes).await?;

    let amount = as_column(counted.amount);
    let row = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(quest.guild_id.clone()),
        quest_id: Set(quest.id.clone()),
        team_key: Set(team.key.clone()),
        team_name: Set(team.name.clone()),
        window_key: Set(window_of(quest)),
        current: Set(amount),
        target: Set(quest.target),
        updated_at: Set(now()),
        ..Default::default()
    };
    let together = Entity::insert(row)
        .on_conflict(
            OnConflict::columns([Column::QuestId, Column::TeamKey, Column::WindowKey])
                .value(
                    Column::Current,
                    Expr::col((Entity, Column::Current)).add(amount),
                )
                .update_columns([Column::TeamName, Column::UpdatedAt])
                .to_owned(),
        )
        .exec_with_returning(&transaction)
        .await?;
    if together.current < quest.target || together.rewarded_at.is_some() {
        transaction.commit().await?;
        return Ok(());
    }

    // The line of the team is held since it was written: only one action finds
    // it reached and unpaid.
    let at = now();
    Entity::update_many()
        .set(ActiveModel {
            rewarded_at: Set(Some(at)),
            completed_at: Set(Some(at)),
            updated_at: Set(at),
            ..Default::default()
        })
        .filter(Column::Id.eq(together.id.as_str()))
        .exec(&transaction)
        .await?;
    let parts: Vec<(String, i32)> = search!(part::Entity =>
        QuestId eq quest.id.as_str(), WindowKey eq together.window_key.as_str(),
        TeamKey eq team.key.as_str(), Current gt 0, asc UserId)
    .into_select()
    .select_only()
    .columns([part::Column::UserId, part::Column::Current])
    .into_tuple()
    .all(&transaction)
    .await?;
    let shares = shares_of(quest, &parts);
    for share in shares
        .iter()
        .filter(|share| share.coins > 0 || share.xp > 0)
    {
        // Always in the same order: two teams paid at once can't block each
        // other.
        characters::earn(
            &transaction,
            counted.data_id,
            &share.user_id,
            share.coins,
            share.xp,
        )
        .await?;
    }
    transaction.commit().await?;

    follow_payment(counted, quest, team, &shares).await;
    Ok(())
}

fn shares_of(quest: &Quest, parts: &[(String, i32)]) -> Vec<Share> {
    let done: Vec<i64> = parts.iter().map(|(_, done)| i64::from(*done)).collect();
    let shared = |whole: i32| teams::shared(&done, i64::from(whole), teams::USUAL_EQUAL_SHARE);
    let (coins, xp, points) = (
        shared(quest.reward_coins),
        shared(quest.reward_xp),
        shared(quest.reward_clan_points),
    );
    parts
        .iter()
        .zip(coins)
        .zip(xp)
        .zip(points)
        .map(|((((user_id, _), coins), xp), points)| Share {
            user_id: user_id.clone(),
            coins,
            xp,
            points,
        })
        .collect()
}

/// The other rewards of a quest paid to a team, once its payment is saved.
async fn follow_payment(counted: &Counted<'_>, quest: &Quest, team: &Team, shares: &[Share]) {
    let Counted {
        engine, guild_id, ..
    } = *counted;
    for share in shares {
        let gained = Gained {
            coins: share.coins,
            ..Gained::default()
        };
        daily_gains::count(&engine.db, guild_id, &share.user_id, gained).await;
        // These aren't shared: everyone who took part gets them.
        free_rewards::give(counted, quest, &share.user_id, None).await;
        count_completed(counted, quest, &share.user_id).await;
    }
    let points = TeamPoints {
        quest,
        team,
        shares,
    };
    if let Err(error) = points.give_points(engine, guild_id).await {
        tracing::error!(%error, guild_id, "points d'équipe d'une quête non versés");
    }
}

/// The points go to the team that completed the quest.
struct TeamPoints<'a> {
    quest: &'a Quest,
    team: &'a Team,
    shares: &'a [Share],
}

impl PaidTogether for TeamPoints<'_> {
    const SOURCE: &'static str = source::RPG_QUEST;

    fn mode(&self) -> &str {
        &self.quest.team_mode
    }

    fn team_key(&self) -> &str {
        &self.team.key
    }

    fn awards(&self) -> Vec<Award> {
        let awards = self.shares.iter().map(|share| Award {
            user_id: share.user_id.clone(),
            amount: share.points,
        });
        awards.collect()
    }
}
