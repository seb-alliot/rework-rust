//! The rules that warn when a figure passes a threshold (`analyticsAlertsService.ts`),
//! weighed every five minutes: each only once for each hour, day or week that is over, and
//! silent for a while once it has warned.
mod readings;
mod rules;
mod warning;

use runique::{chrono::TimeDelta, prelude::*, sea_orm::TransactionTrait};

use self::{
    readings::{Read, Reading},
    rules::Watched,
};
use super::servers_here;
use crate::consent;
use base_bot::presence;
use base_database::db::now;
use discord_shared::checks::failures::Failed;
use entities_measures::{
    analytics_alert_event as event,
    analytics_alert_rule::{Column, Entity, Model},
};

pub async fn weigh_everywhere(engine: &AEngine) -> Result<(), Failed> {
    let rules = search!(Entity => Enabled eq true).all(&engine.db).await?;
    if rules.is_empty() {
        return Ok(());
    }
    let here = servers_here();
    for rule in rules {
        if !here.contains(&rule.guild_id) {
            continue;
        }
        if presence::is_blocked() {
            return Ok(());
        }
        if let Err(error) = weigh(engine, &rule).await {
            tracing::error!(%error, rule = %rule.id, "alerte impossible à évaluer");
        }
    }
    Ok(())
}

async fn weigh(engine: &AEngine, rule: &Model) -> Result<(), DbErr> {
    let db = &engine.db;
    let started_at = now();
    let Some(watched) = Watched::of(rule) else {
        return Ok(());
    };
    let at = started_at - watched.metric.settles_in();
    let period = watched.period(at);
    if is_weighed(rule.last_period_key.as_deref(), &period)
        || !consent::is_given(engine, &rule.guild_id).await
    {
        return Ok(());
    }
    let reading = match readings::read(db, rule, watched, at).await? {
        Read::NotYet => return Ok(()),
        Read::Nothing => None,
        Read::Found(reading) => Some(reading),
    };
    if !claim(db, rule, &period).await? {
        return Ok(());
    }
    let Some(reading) = reading.filter(|reading| rules::is_met(rule, reading)) else {
        return Ok(());
    };
    let silence = TimeDelta::hours(rule.cooldown_hours.into());
    let is_silent = |last: NaiveDateTime| started_at - last < silence;
    if rule.last_triggered_at.is_some_and(is_silent) {
        return Ok(());
    }
    let delivered = warning::send(db, rule, watched, &reading).await;
    write_down(db, rule, (period, started_at), &reading, delivered).await
}

/// Whether the period was weighed, or a later one of the same length: the TypeScript bot
/// doesn't wait for the figures to settle.
fn is_weighed(last: Option<&str>, period: &str) -> bool {
    last.is_some_and(|last| last.len() == period.len() && last >= period)
}

/// Notes the period as weighed; `false` when another run did, or when the rule was turned
/// off meanwhile.
async fn claim(db: &ADb, rule: &Model, period: &str) -> Result<bool, DbErr> {
    let as_read = match rule.last_period_key.as_deref() {
        Some(last) => Column::LastPeriodKey.eq(last),
        None => Column::LastPeriodKey.is_null(),
    };
    let claimed = Entity::update_many()
        .col_expr(Column::LastPeriodKey, Expr::value(period))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Id.eq(rule.id.as_str()))
        .filter(Column::Enabled.eq(true))
        .filter(as_read)
        .exec(db)
        .await?;
    Ok(claimed.rows_affected == 1)
}

/// The silence starts even when nobody could be told: the page shows what happened.
async fn write_down(
    db: &ADb,
    rule: &Model,
    (period, at): (String, NaiveDateTime),
    reading: &Reading,
    delivered: bool,
) -> Result<(), DbErr> {
    let transaction = db.begin().await?;
    Entity::update_many()
        .col_expr(Column::LastTriggeredAt, Expr::value(at))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Id.eq(rule.id.as_str()))
        .exec(&transaction)
        .await?;
    event::ActiveModel {
        guild_id: Set(rule.guild_id.clone()),
        rule_id: Set(rule.id.clone()),
        period_key: Set(period),
        value: Set(reading.value),
        baseline: Set(reading.baseline),
        delivered: Set(delivered),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await
}
