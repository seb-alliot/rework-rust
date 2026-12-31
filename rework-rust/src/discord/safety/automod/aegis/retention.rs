//! What a message said is kept as long as the server keeps its messages; the detection,
//! without it, and the counts are erased much later.
// Bot: aegisRetention.ts, `pruneAegisData`.
use runique::{chrono::TimeDelta, prelude::*, sea_orm::QueryTrait};

use base_database::db::now;
use discord_shared::checks::failures::Failed;
use entities_protection::{
    aegis_detection as detection, aegis_hourly_stat as channel_hour,
    aegis_member_daily_stat as member_day, aegis_topic_daily_stat as topic_day,
};
use entities_servers::guild;

const DETECTIONS_KEPT: TimeDelta = TimeDelta::days(365);
const COUNTS_KEPT: TimeDelta = TimeDelta::days(400);

/// Every night, for all the servers.
pub async fn erase_the_old(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let excerpts = erase_excerpts(db).await?;
    let detections = detection::Entity::delete_many()
        .filter(detection::Column::CreatedAt.lt(now() - DETECTIONS_KEPT))
        .exec(db)
        .await?
        .rows_affected;
    // The days are written so that the text order is that of time.
    let first_kept = (now() - COUNTS_KEPT).format("%Y-%m-%d").to_string();
    let mut counts = 0;
    counts += channel_hour::Entity::delete_many()
        .filter(channel_hour::Column::DateKey.lt(first_kept.as_str()))
        .exec(db)
        .await?
        .rows_affected;
    counts += member_day::Entity::delete_many()
        .filter(member_day::Column::DateKey.lt(first_kept.as_str()))
        .exec(db)
        .await?
        .rows_affected;
    counts += topic_day::Entity::delete_many()
        .filter(topic_day::Column::DateKey.lt(first_kept.as_str()))
        .exec(db)
        .await?
        .rows_affected;
    if excerpts + detections + counts > 0 {
        tracing::info!(excerpts, detections, counts, "données AegisAI purgées");
    }
    Ok(())
}

/// One query for each length of time a server chose.
async fn erase_excerpts(db: &ADb) -> Result<u64, DbErr> {
    let lengths: Vec<i32> = guild::Entity::find()
        .select_only()
        .column(guild::Column::MessageLoggingRetentionDays)
        .distinct()
        .into_tuple()
        .all(db)
        .await?;
    let mut erased = 0;
    for days in lengths {
        let of_those = guild::Entity::find()
            .select_only()
            .column(guild::Column::Id)
            .filter(guild::Column::MessageLoggingRetentionDays.eq(days))
            .into_query();
        erased += detection::Entity::update_many()
            .col_expr(
                detection::Column::Excerpt,
                Expr::value(Option::<String>::None),
            )
            .filter(detection::Column::Excerpt.is_not_null())
            .filter(detection::Column::CreatedAt.lt(now() - TimeDelta::days(days.into())))
            .filter(detection::Column::GuildId.in_subquery(of_those))
            .exec(db)
            .await?
            .rows_affected;
    }
    Ok(erased)
}
