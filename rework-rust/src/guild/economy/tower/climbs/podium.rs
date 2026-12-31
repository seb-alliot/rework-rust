//! The podium of the climb of the day: the three best of the day before receive their
//! shards, once.
use runique::{
    prelude::*,
    sea_orm::{DatabaseTransaction, TransactionTrait},
};
use sea_query::ExprTrait;

use super::{ACTIVE, Mode, day_of};
use crate::tower::rankings::{Climb, daily_ranking};
use base_database::{data_server::data_servers_of, db::now};
use entities_games::{
    rpg_tower_config as tower, rpg_tower_profile as climber, rpg_tower_run as run,
};
use guild_rpg::tower::numbers::daily::PODIUM;

/// The servers that climb together: a network shares its ranking, but each of its servers
/// keeps its own settings.
#[derive(Default)]
struct Climbers {
    /// All of them, the closed ones included: the last day paid is written on each.
    members: Vec<String>,
    /// Those whose climb of the day is open, and are served here.
    open: Vec<String>,
    last_paid: Option<String>,
}

/// Pays the podiums whose day is over, on the servers `is_ours`. One that fails doesn't
/// hold back the others.
// Bot: `payTowerDailyPodiums` went by server: inside a network, each one paid the same
// podium again.
pub async fn pay_due(db: &ADb, is_ours: fn(&str) -> bool) -> Result<(), DbErr> {
    for (data_id, climbers) in groups(db, is_ours).await? {
        if climbers.open.is_empty() {
            continue;
        }
        match pay_group(db, &data_id, climbers).await {
            Ok(0) => {}
            Ok(paid) => tracing::info!(data_id, paid, "podium du défi de la Tour payé"),
            Err(error) => tracing::error!(%error, data_id, "podium du défi de la Tour non payé"),
        }
    }
    Ok(())
}

async fn groups(db: &ADb, is_ours: fn(&str) -> bool) -> Result<HashMap<String, Climbers>, DbErr> {
    let towers: Vec<(String, bool, bool, Option<String>)> = tower::Entity::find()
        .select_only()
        .columns([
            tower::Column::GuildId,
            tower::Column::Enabled,
            tower::Column::DailyEnabled,
            tower::Column::DailyPaidKey,
        ])
        .into_tuple()
        .all(db)
        .await?;
    let ids: Vec<&str> = towers.iter().map(|(id, ..)| id.as_str()).collect();
    let mut data_ids = data_servers_of(db, &ids, run::Entity).await;
    let mut groups: HashMap<String, Climbers> = HashMap::new();
    for (guild_id, is_enabled, has_daily, last_paid) in towers {
        let data_id = data_ids.remove(&guild_id);
        let group = data_id.unwrap_or_else(|| guild_id.clone());
        let group = groups.entry(group).or_default();
        if is_enabled && has_daily && is_ours(&guild_id) {
            group.open.push(guild_id.clone());
        }
        group.last_paid = Ord::max(group.last_paid.take(), last_paid);
        group.members.push(guild_id);
    }
    Ok(groups)
}

/// Pays what is due to a group, and gives how many places were.
async fn pay_group(db: &ADb, data_id: &str, climbers: Climbers) -> Result<usize, DbErr> {
    // Its servers may be on two clocks: a day is over once it is for all of them.
    let mut yesterday = None;
    for guild_id in &climbers.open {
        let before = day_of(db, guild_id).await?.pred_opt();
        yesterday = match (yesterday, before) {
            (Some(known), Some(before)) => Some(Ord::min(known, before)),
            (known, before) => known.or(before),
        };
    }
    let Some(yesterday) = yesterday else {
        return Ok(0);
    };
    let mut paid = 0;
    // The day before first: a climb kept open for a whole day mustn't cost its podium.
    for day in [yesterday.pred_opt(), Some(yesterday)]
        .into_iter()
        .flatten()
    {
        let key = day.to_string();
        if climbers.last_paid.as_ref().is_some_and(|last| *last >= key) {
            continue;
        }
        // Its last climbs may still change the ranking of yesterday.
        if day == yesterday && has_climbs(db, data_id, &key).await? {
            break;
        }
        paid += pay(db, data_id, &climbers.members, &key).await?;
    }
    Ok(paid)
}

async fn has_climbs(db: &ADb, data_id: &str, day: &str) -> Result<bool, DbErr> {
    let under_way = search!(run::Entity =>
        GuildId eq data_id, Mode eq Mode::Daily.name(), DailyKey eq day, Status eq ACTIVE);
    Ok(under_way.count(db).await? > 0)
}

async fn pay(db: &ADb, data_id: &str, members: &[String], day: &str) -> Result<usize, DbErr> {
    let ranking = daily_ranking(db, data_id, day).await?;
    let podium: Vec<(i32, Climb)> = PODIUM
        .into_iter()
        .zip(ranking)
        .filter(|(_, (_, floors, ..))| *floors > 0)
        .collect();
    let transaction = db.begin().await?;
    if is_paid(&transaction, members, day).await? {
        return Ok(0);
    }
    tower::Entity::update_many()
        .col_expr(tower::Column::DailyPaidKey, Expr::value(day))
        .col_expr(tower::Column::UpdatedAt, Expr::value(now()))
        .filter(tower::Column::GuildId.is_in(members.iter().map(String::as_str)))
        .exec(&transaction)
        .await?;
    for (shards, (user_id, ..)) in &podium {
        let more = |column: climber::Column| Expr::col(column).add(*shards);
        climber::Entity::update_many()
            .col_expr(climber::Column::Shards, more(climber::Column::Shards))
            .col_expr(
                climber::Column::LifetimeShards,
                more(climber::Column::LifetimeShards),
            )
            .col_expr(climber::Column::UpdatedAt, Expr::value(now()))
            .filter(climber::Column::GuildId.eq(data_id))
            .filter(climber::Column::UserId.eq(user_id.as_str()))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(podium.len())
}

/// Whether another pass paid the day meanwhile. The towers are held until the end.
async fn is_paid(
    transaction: &DatabaseTransaction,
    members: &[String],
    day: &str,
) -> Result<bool, DbErr> {
    let paid: Vec<Option<String>> = tower::Entity::find()
        .select_only()
        .column(tower::Column::DailyPaidKey)
        .filter(tower::Column::GuildId.is_in(members.iter().map(String::as_str)))
        .order_by_asc(tower::Column::GuildId)
        .lock_exclusive()
        .into_tuple()
        .all(transaction)
        .await?;
    Ok(paid.iter().flatten().any(|paid| paid.as_str() >= day))
}
