//! What a case takes the day it turns critical: the steps of the crisis in its plan, and
//! a day to look at it again.
// Bot: wellbeingCrisis.ts.
use runique::{chrono::TimeDelta, prelude::*, sea_orm::DatabaseTransaction};

use crate::{
    Cell,
    cases::{
        case_record::{Done, add_events},
        follow_up::case_plans::add_many,
    },
    setup::words_of_new_case::steps_of_crisis,
};
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_support::{wellbeing_case as case, wellbeing_case_event as event};

const CRITICAL: &str = "CRITICAL";
/// What the history says once the steps are in.
const APPLIED: &str = "CRISIS_PROTOCOL";
/// When a critical case without a day to look at it again gets one.
const REVIEW_HOURS: i64 = 48;

/// Adds the steps of a crisis to a case already locked, when it just turned critical and
/// never had them. `previous` is its severity until now, `None` for a new one.
pub async fn apply_if_due(
    transaction: &DatabaseTransaction,
    cell: &Cell,
    case: &case::Model,
    previous: Option<&str>,
) -> Result<(), Failure> {
    let config = cell.config.as_ref();
    let is_on = config.is_none_or(|config| config.crisis_protocol);
    if !is_on || case.severity != CRITICAL || previous == Some(CRITICAL) {
        return Ok(());
    }
    let applied = search!(event::Entity => CaseId eq case.id.as_str(), Kind eq APPLIED)
        .into_select()
        .count(transaction)
        .await?;
    if applied > 0 {
        return Ok(());
    }

    let at = now();
    let steps = steps_of_crisis(config);
    let tasks = steps
        .iter()
        .map(|(label, hours)| (label.as_str(), Some(at + TimeDelta::hours(*hours))));
    let count = add_many(transaction, cell, &case.id, tasks.collect()).await?;
    let count = count.to_string();
    let mut done: Vec<Done<'_>> = vec![(APPLIED, Some(count.as_str()))];

    let review_at = at + TimeDelta::hours(REVIEW_HOURS);
    let review_day = iso_date(&review_at);
    if case.review_at.is_none() {
        let changes = case::ActiveModel {
            id: Set(case.id.clone()),
            review_at: Set(Some(review_at)),
            review_reminded_at: Set(None),
            ..Default::default()
        };
        changes.update(transaction).await?;
        done.push(("REVIEW", Some(review_day.as_str())));
    }
    add_events(transaction, cell, &case.id, &done).await?;
    Ok(())
}
