//! `POST /seasons/{season_id}/end`: closes a season before its date. Its ranking is
//! written down, its rewards are given, and the next one opens when it was asked.
mod former_roles;
mod gifts;
pub mod missing_rewards;
pub(super) mod planned;

use runique::{
    chrono::TimeDelta,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::{ConnectionTrait, DatabaseTransaction, TransactionTrait},
};

use super::{
    season_announcements,
    season_input::{FEWEST_DAYS, MOST_DAYS, SeasonInput},
    season_planning,
    season_rewards::{Prize, RANKS, TIERS},
    season_standings::{self, Counted, SeasonLine, ShownTotal},
    seasons::{SEASONS, SeasonInPath, tell},
};
use crate::{Right, enter_to_change};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use base_web::response::{Failure, done};
use entities_progression::{
    leveling_season as season, leveling_season::SeasonStatus, season_baseline as opening,
    season_snapshot as archived,
};
use guild_core::{access::Own, network::data_server_of, provisioning::to_the_end};
use guild_prestige::season_closing as prestige_closing;
use planned::Outcome;

/// The members written down.
const MOST_ARCHIVED: u64 = 100;
/// Those kept on the season itself.
const FINAL_LEADERBOARD: usize = 20;

pub async fn end(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(SeasonInPath { season_id }): Path<SeasonInPath>,
) -> Result<Response, Failure> {
    enter_to_change(&engine.db, &member, SEASONS, Right::Configure).await?;
    let guild_id = member.guild_id;
    let is_closed = to_the_end(async move { close(&engine, &guild_id, &season_id).await }).await?;
    if is_closed {
        Ok(done())
    } else {
        let status = StatusCode::BAD_REQUEST;
        Err(Failure::named(status, "sea_end_failed", &[]))
    }
}

/// Closes a season and gives what it earned. `false` when it doesn't run, or when another request closed it first.
pub async fn close(engine: &AEngine, guild_id: &str, season_id: &str) -> Result<bool, Failure> {
    let db = &engine.db;
    let data_id = data_server_of(db, guild_id, season::Entity).await;
    let season = search!(season::Entity => Id eq season_id, GuildId eq data_id.as_str(),
        Status eq SeasonStatus::Active)
    .first(db)
    .await?;
    let Some(season) = season else {
        return Ok(false);
    };
    let tiers = TIERS.stored(season.tiers.as_ref());
    let Some(frozen) = freeze(db, guild_id, &season, &tiers).await? else {
        return Ok(false);
    };
    tell(engine, guild_id).await;

    let ranks = RANKS.stored(season.rewards.as_ref());
    let top_role = season.top_role_id.as_deref();
    let of_ranks = planned::of_ranks(&ranks, &frozen.standings, top_role);
    let of_tiers = planned::of_tiers(&tiers, &frozen.above_lowest);
    let reached: Vec<(i64, usize)> = tiers
        .iter()
        .map(|tier| {
            let of_tier = |gift: &&planned::Planned| gift.tier_xp == Some(tier.from);
            (tier.from, of_tiers.iter().filter(of_tier).count())
        })
        .collect();
    let plan = [of_ranks.as_slice(), of_tiers.as_slice()].concat();

    if let (Some(top_role), Some(winner)) = (top_role, frozen.standings.first()) {
        former_roles::release_top_role(db, guild_id, top_role, &winner.user_id).await;
    }
    former_roles::take_back(db, guild_id, &season, &plan).await;
    let outcomes = gifts::give(engine, guild_id, &plan).await;
    if !outcomes.is_empty() {
        write_outcomes(db, &season.id, &outcomes).await?;
    }
    // The points of the prestige follow the same calendar, without rewards of their own.
    if let Err(error) = prestige_closing::close(engine, guild_id, &season.id).await {
        tracing::error!(
            ?error,
            guild_id,
            "classement du prestige non clos avec la saison"
        );
    }

    let winner = frozen.standings.first();
    let event = BusinessEvent::SeasonEnded {
        season_id: season.id.clone(),
        number: season.number.into(),
        name: season.name.clone(),
        participants: frozen.totals.participants,
        winner_id: winner.map(|winner| winner.user_id.clone()),
        winner_xp: winner.map_or(0, |winner| winner.xp.into()),
    };
    announce(guild_id, &event);
    let standings = &frozen.standings;
    season_announcements::tell_end(db, guild_id, &season, standings, &of_ranks, &reached).await;
    tracing::info!(guild_id, season_id, "saison terminée");
    if season.auto_renew
        && let Err(error) = open_next(engine, guild_id, &season).await
    {
        tracing::error!(?error, guild_id, season_id, "saison suivante non ouverte");
    }
    Ok(true)
}

/// Where the members stood at the end.
struct Frozen {
    standings: Vec<SeasonLine>,
    /// All those above the lowest tier, not only the ones written down, and their XP.
    above_lowest: Vec<(String, i32)>,
    totals: ShownTotal,
}

/// Ends the season and writes its ranking down; `None` when another request did it first.
/// All that reads what the members had at the start is done here, before it is removed.
async fn freeze(
    db: &ADb,
    guild_id: &str,
    season: &season::Model,
    tiers: &[Prize],
) -> Result<Option<Frozen>, DbErr> {
    let (data_id, season_id) = (season.guild_id.as_str(), season.id.as_str());
    let kept_out = season_standings::kept_out(db, guild_id).await?;
    let end = Ord::min(season.end_date, now());
    let transaction = db.begin().await?;
    let ended = season::Entity::update_many()
        .set(season::ActiveModel {
            status: Set(SeasonStatus::Ended),
            end_date: Set(end),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(season::Column::Id.eq(season_id))
        .filter(season::Column::Status.eq(SeasonStatus::Active))
        .exec(&transaction)
        .await?;
    if ended.rows_affected == 0 {
        return Ok(None);
    }

    let counted = Counted {
        season_id,
        start: season.start_date,
        end,
    };
    let standings = season_standings::under_way(
        &transaction,
        guild_id,
        data_id,
        counted,
        &kept_out,
        MOST_ARCHIVED,
    )
    .await?;
    let above_lowest = match tiers.first() {
        Some(lowest) => {
            season_standings::above(&transaction, data_id, season_id, lowest.from, &kept_out)
                .await?
        }
        None => Vec::new(),
    };
    let totals = season_standings::totals(&transaction, data_id, season_id, &kept_out).await?;
    write_down(&transaction, guild_id, season_id, &standings, &totals).await?;
    transaction.commit().await?;
    Ok(Some(Frozen {
        standings,
        above_lowest,
        totals,
    }))
}

async fn write_down(
    transaction: &DatabaseTransaction,
    guild_id: &str,
    season_id: &str,
    standings: &[SeasonLine],
    totals: &ShownTotal,
) -> Result<(), DbErr> {
    let as_column = |count: i64| i32::try_from(count).unwrap_or(i32::MAX);
    if !standings.is_empty() {
        let lines = standings.iter().map(|line| archived::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(guild_id.to_string()),
            season_id: Set(season_id.to_string()),
            user_id: Set(line.user_id.clone()),
            xp: Set(line.xp),
            level: Set(line.level),
            rank: Set(as_column(line.rank)),
            messages_count: Set(as_column(line.messages_count)),
            voice_minutes: Set(as_column(line.voice_minutes)),
            ..Default::default()
        });
        archived::Entity::insert_many(lines)
            .on_conflict_do_nothing_on([archived::Column::SeasonId, archived::Column::UserId])
            .exec_without_returning(transaction)
            .await?;
    }
    let first: Vec<Value> = standings
        .iter()
        .take(FINAL_LEADERBOARD)
        .map(|line| {
            json!({
                "userId": line.user_id,
                "xp": line.xp,
                "level": line.level,
                "rank": line.rank,
            })
        })
        .collect();
    let figures = json!({
        "participants": totals.participants,
        "totalXp": totals.total_xp,
        "topXp": standings.first().map_or(0, |winner| winner.xp),
    });
    let kept = season::ActiveModel {
        final_leaderboard: Set(Some(first.into())),
        stats: Set(Some(figures)),
        ..Default::default()
    };
    write_on(transaction, season_id, kept).await?;
    opening::Entity::delete_many()
        .filter(opening::Column::SeasonId.eq(season_id))
        .exec(transaction)
        .await?;
    Ok(())
}

/// Writes these columns on the season.
async fn write_on<C: ConnectionTrait>(
    db: &C,
    season_id: &str,
    mut changes: season::ActiveModel,
) -> Result<(), DbErr> {
    changes.updated_at = Set(now());
    season::Entity::update_many()
        .set(changes)
        .filter(season::Column::Id.eq(season_id))
        .exec(db)
        .await?;
    Ok(())
}

/// What the members really got.
async fn write_outcomes(db: &ADb, season_id: &str, outcomes: &[Outcome]) -> Result<(), DbErr> {
    let changes = season::ActiveModel {
        granted_rewards: Set(Some(json!(outcomes))),
        ..Default::default()
    };
    write_on(db, season_id, changes).await
}

/// Opens the season that follows, with the same settings and for as long as this one was
/// planned for, not as long as it ran. One already planned comes first: the staff chose it.
async fn open_next(engine: &AEngine, guild_id: &str, ended: &season::Model) -> Result<(), Failure> {
    let planned = search!(season::Entity =>
        GuildId eq ended.guild_id.as_str(), Status eq SeasonStatus::Upcoming)
    .count(&engine.db)
    .await?;
    if planned > 0 {
        return Ok(());
    }
    let hours = (ended.end_date - ended.start_date).num_seconds() as f64 / 3600.0;
    let days = ((hours / 24.0).round() as i64).clamp(FEWEST_DAYS, MOST_DAYS);
    let start = now();
    let next = SeasonInput {
        name: ended.name.clone(),
        start,
        end: start + TimeDelta::days(days),
        rewards: RANKS.stored(ended.rewards.as_ref()),
        tiers: TIERS.stored(ended.tiers.as_ref()),
        top_role_id: ended.top_role_id.clone(),
        announce_channel_id: ended.announce_channel_id.clone(),
        renews: true,
        reminds: ended.remind_before_end,
    };
    season_planning::create(engine, guild_id, &next).await?;
    Ok(())
}
