//! Who turned a module on, who uses it, and how it runs.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::FromQueryResult;

use crate::analytics::UtcDays;
use entities_measures::{
    module_activation_stat as activation, module_performance_stat as performance,
    module_usage_stat as usage,
};

/// The servers each name is on for.
pub(super) async fn activations(db: &ADb) -> Result<Vec<(String, i64)>, DbErr> {
    activation::Entity::find()
        .select_only()
        .column(activation::Column::ModuleName)
        .column_as(activation::Column::Id.count(), "servers")
        .filter(activation::Column::Enabled.eq(true))
        .filter(activation::Column::GuildId.is_not_null())
        .group_by(activation::Column::ModuleName)
        .into_tuple()
        .all(db)
        .await
}

#[derive(FromQueryResult)]
pub(super) struct Used {
    pub(super) module_name: String,
    pub(super) guild_id: String,
    pub(super) commands: i64,
    pub(super) api_calls: i64,
    pub(super) events: i64,
    pub(super) user_days: i64,
}

fn used_during(days: UtcDays) -> Select<usage::Entity> {
    let (first, last) = days.keys();
    usage::Entity::find()
        .filter(usage::Column::DateKey.between(first, last))
        .filter(usage::Column::GuildId.is_not_null())
        .select_only()
}

pub(super) async fn used(db: &ADb, days: UtcDays) -> Result<Vec<Used>, DbErr> {
    used_during(days)
        .column_as(usage::Column::ModuleName, "module_name")
        .column_as(usage::Column::GuildId, "guild_id")
        .column_as(usage::Column::CommandExecutions.sum(), "commands")
        .column_as(usage::Column::ApiCalls.sum(), "api_calls")
        .column_as(usage::Column::EventTriggers.sum(), "events")
        .column_as(usage::Column::UniqueUsers.sum(), "user_days")
        .group_by(usage::Column::ModuleName)
        .group_by(usage::Column::GuildId)
        .into_model()
        .all(db)
        .await
}

/// Everything counted during `days`, for each value of `column`.
pub(super) async fn used_by(
    db: &ADb,
    days: UtcDays,
    column: usage::Column,
) -> Result<Vec<(String, i64)>, DbErr> {
    let counts: Vec<(String, i64, i64, i64)> = used_during(days)
        .column(column)
        .column_as(usage::Column::CommandExecutions.sum(), "commands")
        .column_as(usage::Column::ApiCalls.sum(), "api_calls")
        .column_as(usage::Column::EventTriggers.sum(), "events")
        .group_by(column)
        .into_tuple()
        .all(db)
        .await?;
    let counts = counts.into_iter();
    Ok(counts
        .map(|(value, commands, api_calls, events)| (value, commands + api_calls + events))
        .collect())
}

/// The time all the runs of a day took: its mean, times its runs.
fn time_spent() -> sea_query::Expr {
    use sea_query::{Expr, ExprTrait};
    Expr::col(performance::Column::AvgExecutionTimeMs)
        .mul(Expr::col(performance::Column::TotalExecutions))
        .sum()
}

#[derive(FromQueryResult)]
pub(super) struct Ran {
    pub(super) module_name: String,
    pub(super) executions: i64,
    pub(super) total_ms: f64,
    pub(super) longest_ms: f64,
    pub(super) errors: i64,
}

pub(super) async fn module_runs(db: &ADb, days: UtcDays) -> Result<Vec<Ran>, DbErr> {
    let (first, last) = days.keys();
    performance::Entity::find()
        .select_only()
        .column_as(performance::Column::ModuleName, "module_name")
        .column_as(performance::Column::TotalExecutions.sum(), "executions")
        .column_as(time_spent(), "total_ms")
        .column_as(performance::Column::MaxExecutionTimeMs.max(), "longest_ms")
        .column_as(performance::Column::ErrorCount.sum(), "errors")
        .filter(performance::Column::DateKey.between(first, last))
        .filter(performance::Column::GuildId.is_not_null())
        .group_by(performance::Column::ModuleName)
        .into_model()
        .all(db)
        .await
}
