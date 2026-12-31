//! The reports whose day has come (`runAnalyticsReports`). They are written and sent in
//! `guild_analytics`, as when the dashboard asks for one at once.
use runique::prelude::*;

use super::servers_here;
use crate::consent;
use base_bot::presence;
use base_database::db::{now, read_column};
use base_scheduling::{calendar::Rhythm, time_zones::zone_of};
use discord_shared::checks::failures::Failed;
use entities_measures::analytics_report_schedule::{Column, Entity, Model};
use entities_servers::guild;
use guild_analytics::kept::report_schedules::sent_report::deliver;

pub async fn send_due(engine: &AEngine) -> Result<(), Failed> {
    let due = search!(Entity => Enabled eq true, NextRunAt lte now(), asc NextRunAt)
        .all(&engine.db)
        .await?;
    if due.is_empty() {
        return Ok(());
    }
    let here = servers_here();
    for schedule in due {
        if !here.contains(&schedule.guild_id) {
            continue;
        }
        if presence::is_blocked() {
            return Ok(());
        }
        if let Err(error) = send(engine, &schedule).await {
            tracing::error!(%error, schedule = %schedule.id, "rapport non envoyé");
        }
    }
    Ok(())
}

async fn send(engine: &AEngine, schedule: &Model) -> Result<(), DbErr> {
    let db = &engine.db;
    if !plan_next(db, schedule).await? || !consent::is_given(engine, &schedule.guild_id).await {
        return Ok(());
    }
    match deliver(engine, schedule).await {
        Ok(true) => {
            Entity::update_many()
                .col_expr(Column::LastSentAt, Expr::value(now()))
                .col_expr(Column::UpdatedAt, Expr::value(now()))
                .filter(Column::Id.eq(schedule.id.as_str()))
                .exec(db)
                .await?;
        }
        Ok(false) => {}
        Err(error) => {
            tracing::error!(?error, schedule = %schedule.id, "rapport impossible à écrire");
        }
    }
    Ok(())
}

/// Sets the next sending before this one: a failure doesn't send it again and again.
/// `false` when another run has it, or when it was changed or turned off meanwhile.
async fn plan_next(db: &ADb, schedule: &Model) -> Result<bool, DbErr> {
    let zone = read_column::<guild::Entity, String>(
        db,
        guild::Column::Timezone,
        (guild::Column::Id, schedule.guild_id.as_str()),
    )
    .await?;
    let rhythm = Rhythm {
        is_monthly: schedule.frequency == "monthly",
        weekday: schedule.weekday,
        month_day: schedule.month_day,
        hour: schedule.hour,
    };
    let next = rhythm.next_after(now(), zone_of(zone.as_deref()));
    let planned = Entity::update_many()
        .col_expr(Column::NextRunAt, Expr::value(next))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Id.eq(schedule.id.as_str()))
        .filter(Column::Enabled.eq(true))
        .filter(Column::NextRunAt.eq(schedule.next_run_at))
        .exec(db)
        .await?;
    Ok(planned.rows_affected == 1)
}
