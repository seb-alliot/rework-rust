//! What the end of a season does to the prestige ranking: it is written down, and each
//! member goes on with a share of their points.
use runique::prelude::*;
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};

use super::{
    change_settings::spread,
    global_ranking,
    ladder::{self, Tier},
    tier_roles::catch_up::{self, Started},
};
use base_database::db::now;
use base_database::ranked_settings;
use base_redis::shared_with_bot::forget_key;
use base_web::response::Failure;
use entities_progression::{ranked_member as ranked, ranked_season_entry as archived};
use guild_core::network::data_server_of;

/// The members written down.
const MOST_ARCHIVED: u64 = 500;
/// A quarter of the points stays: enough for the past season to still count, too little
/// for the ranking to be settled as it starts again.
const POINTS_DIVIDED_BY: i32 = 4;

/// Closes the ranking along with the season `season_id`. Nothing happens on a server
/// without prestige.
pub async fn close(engine: &AEngine, guild_id: &str, season_id: &str) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server_of(db, guild_id, ranked::Entity).await;
    let settings = ranked_settings::settings(db, &data_id).await?;
    let Some(settings) = settings.filter(|settings| settings.enabled) else {
        return Ok(());
    };
    let tiers = ladder::in_force(Some(&settings));
    let regraded = if settings.tier_roles_enabled {
        above_first_tier(db, &data_id, &tiers).await?
    } else {
        HashSet::new()
    };

    let transaction = db.begin().await?;
    let archived = archive(&transaction, &data_id, season_id, &tiers).await?;
    keep_a_share(&transaction, &data_id, &tiers).await?;
    transaction.commit().await?;

    if !regraded.is_empty() {
        give_roles_again(db, guild_id, &regraded).await;
    }
    forget_key(engine, global_ranking::KEPT_UNDER).await;
    tracing::info!(
        guild_id,
        archived,
        "classement du prestige clos avec la saison"
    );
    Ok(())
}

/// Those whose role may change: points only go down here, so who is in the first tier
/// stays in it.
async fn above_first_tier(
    db: &ADb,
    data_id: &str,
    tiers: &[Tier],
) -> Result<HashSet<String>, DbErr> {
    let Some(second) = tiers.get(1) else {
        return Ok(HashSet::new());
    };
    let members: Vec<String> = search!(ranked::Entity => GuildId eq data_id, Rp gte second.min_rp)
        .into_select()
        .select_only()
        .column(ranked::Column::UserId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(members.into_iter().collect())
}

/// Writes down the first members, in the transaction that takes their points; gives how
/// many.
async fn archive(
    transaction: &DatabaseTransaction,
    data_id: &str,
    season_id: &str,
    tiers: &[Tier],
) -> Result<usize, DbErr> {
    let first = search!(ranked::Entity => GuildId eq data_id, Rp gt 0, desc Rp, asc UserId)
        .into_select()
        .limit(MOST_ARCHIVED)
        .all(transaction)
        .await?;
    if first.is_empty() {
        return Ok(0);
    }
    let count = first.len();
    let lines = first.into_iter().zip(1_i32..).map(|(member, rank)| {
        let reached = ladder::place_on_ladder(i64::from(member.rp), tiers).tier;
        archived::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(data_id.to_string()),
            season_id: Set(season_id.to_string()),
            user_id: Set(member.user_id),
            rp: Set(member.rp),
            rank: Set(rank),
            tier_key: Set(reached.key.clone()),
            peak_rp: Set(member.peak_rp),
            best_streak: Set(member.best_streak),
            ..Default::default()
        }
    });
    archived::Entity::insert_many(lines)
        .on_conflict_do_nothing_on([archived::Column::SeasonId, archived::Column::UserId])
        .exec_without_returning(transaction)
        .await?;
    Ok(count)
}

/// The points a member goes on with. Between whole numbers, the database drops what is
/// after the point.
fn share() -> Expr {
    use sea_query::ExprTrait;

    Expr::col(ranked::Column::Rp).div(POINTS_DIVIDED_BY)
}

/// Leaves every member with their share, in the tier it gives them, and with nothing of
/// what they reached during the season.
async fn keep_a_share(
    transaction: &DatabaseTransaction,
    data_id: &str,
    tiers: &[Tier],
) -> Result<(), DbErr> {
    let forgotten = || ranked::ActiveModel {
        peak_tier_key: Set(None),
        previous_tier_key: Set(None),
        last_decay_date: Set(None),
        updated_at: Set(now()),
        ..Default::default()
    };
    ranked::Entity::update_many()
        .set(forgotten())
        .col_expr(ranked::Column::Rp, share())
        .col_expr(ranked::Column::PeakRp, share())
        .filter(ranked::Column::GuildId.eq(data_id))
        .filter(ranked::Column::Rp.gt(0))
        .exec(transaction)
        .await?;
    spread(transaction, data_id, tiers).await?;

    let lowest = tiers.first().map(|tier| tier.key.clone());
    ranked::Entity::update_many()
        .set(ranked::ActiveModel {
            peak_rp: Set(0),
            tier_key: lowest.map_or(NotSet, Set),
            ..forgotten()
        })
        .filter(ranked::Column::GuildId.eq(data_id))
        .filter(ranked::Column::Rp.lte(0))
        .exec(transaction)
        .await?;
    Ok(())
}

/// The season is closed by now: what keeps the roles from following goes to the log.
async fn give_roles_again(db: &ADb, guild_id: &str, regraded: &HashSet<String>) {
    let why = match catch_up::start(db, guild_id, Some(regraded)).await {
        Ok(Started::Now) => return,
        Ok(Started::Before) => "already_running",
        Ok(Started::Not(why)) => why,
        Err(error) => {
            tracing::warn!(
                ?error,
                guild_id,
                "rôles de palier non repris après la saison"
            );
            return;
        }
    };
    tracing::warn!(guild_id, why, "rôles de palier non repris après la saison");
}
