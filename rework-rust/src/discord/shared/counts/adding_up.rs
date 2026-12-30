//! How a count is added to the line already there, in the query itself: two bots write
//! the same lines.
use runique::prelude::*;
use sea_query::{Alias, CaseStatement, Func, OnConflict};

use entities_measures::{
    command_usage_daily_stat as daily, dashboard_command_usage as usage,
    module_performance_stat as speed, module_usage_stat as module_use,
};

/// The value the line already there has in `column`, and the one being written.
fn both<C: ColumnTrait>(column: C) -> (Expr, Expr) {
    let there = Expr::col(column.as_column_ref());
    let written = Expr::col((Alias::new("excluded"), column));
    (there, written)
}

/// The two added up.
pub fn sum<C: ColumnTrait>(column: C) -> Expr {
    use sea_query::ExprTrait;

    let (there, written) = both(column);
    there.add(written)
}

/// The larger of the two.
pub fn largest<C: ColumnTrait>(column: C) -> Expr {
    let (there, written) = both(column);
    Func::greatest([there, written]).into()
}

pub(super) fn more_uses() -> OnConflict {
    use usage::Column;

    OnConflict::columns([Column::GuildId, Column::CommandName, Column::UserId])
        .value(Column::Count, sum(Column::Count))
        .update_column(Column::LastUsedAt)
        .to_owned()
}

pub(super) fn more_of_the_day() -> OnConflict {
    use daily::Column;

    OnConflict::columns([
        Column::GuildId,
        Column::DateKey,
        Column::CommandName,
        Column::UserId,
    ])
    .value(Column::Uses, sum(Column::Uses))
    .value(Column::Errors, sum(Column::Errors))
    .value(Column::TotalMs, sum(Column::TotalMs))
    .update_column(Column::UpdatedAt)
    .to_owned()
}

pub(super) fn more_of_the_module() -> OnConflict {
    use module_use::Column;

    OnConflict::columns([Column::GuildId, Column::ModuleName, Column::DateKey])
        .value(Column::CommandExecutions, sum(Column::CommandExecutions))
        .value(Column::EventTriggers, sum(Column::EventTriggers))
        .value(Column::UniqueUsers, sum(Column::UniqueUsers))
        .update_column(Column::UpdatedAt)
        .to_owned()
}

/// The means weigh what each line counted.
pub(super) fn mean_of_both() -> OnConflict {
    use sea_query::ExprTrait;
    use speed::Column;

    let (runs_there, runs_written) = both(Column::TotalExecutions);
    let (mean_there, mean_written) = both(Column::AvgExecutionTimeMs);
    let total = mean_there
        .mul(runs_there.clone())
        .add(mean_written.mul(runs_written));
    let (longest_there, longest_written) = both(Column::MaxExecutionTimeMs);
    let (shortest_there, shortest_written) = both(Column::MinExecutionTimeMs);
    // A line that never counted anything says zero, which isn't its shortest run.
    let shortest = CaseStatement::new()
        .case(runs_there.eq(0), shortest_written.clone())
        .finally(Func::least([shortest_there, shortest_written]));
    let rate = |column: Column| {
        Expr::value(100.0)
            .mul(sum(column))
            .div(sum(Column::TotalExecutions))
    };
    OnConflict::columns([Column::GuildId, Column::ModuleName, Column::DateKey])
        .value(
            Column::AvgExecutionTimeMs,
            total.div(sum(Column::TotalExecutions)),
        )
        .value(
            Column::MaxExecutionTimeMs,
            Func::greatest([longest_there, longest_written]),
        )
        .value(Column::MinExecutionTimeMs, shortest)
        .value(Column::TotalExecutions, sum(Column::TotalExecutions))
        .value(Column::ErrorCount, sum(Column::ErrorCount))
        .value(Column::SuccessCount, sum(Column::SuccessCount))
        .value(Column::ErrorRate, rate(Column::ErrorCount))
        .value(Column::SuccessRate, rate(Column::SuccessCount))
        .update_column(Column::UpdatedAt)
        .to_owned()
}
