//! Which positions are open: a form that recruits closes by itself once enough
//! candidates wait or were taken, and opens again when they no longer are.
// Bot: recruitmentPanelService.ts, recruitmentFormAvailability.ts.
pub mod panels;

use runique::{prelude::*, utils::aliases::ADb};
use sea_query::ExprTrait;

use entities_questionnaires::{
    custom_form as form,
    recruitment_candidature::{self as candidature, CandidatureStatus},
};

/// The closing date of the form has passed.
pub const PAST_ITS_DATE: &str = "DATE";
/// The form received as many answers as it takes.
pub const FULL: &str = "FULL";
const ENOUGH_TAKEN: &str = "ACCEPTED";
const ENOUGH_WAITING: &str = "PENDING";

/// Every candidate ever taken counts, not only those since the last opening.
const COUNTS_ALL: &str = "TOTAL";

/// Whether the date or the number of answers closed the form, not the staff nor its
/// recruitment.
pub fn is_closed_by_its_limits(reason: Option<&str>) -> bool {
    matches!(reason, Some(PAST_ITS_DATE | FULL))
}

/// Whether the form is open, and what closed it by itself.
type Opening = (bool, Option<&'static str>);

/// `None` when nothing changes: what the staff closed by hand stays closed, and a date
/// or a number of answers isn't lifted here.
fn next_opening(form: &form::Model, waiting: i64, taken: i64) -> Option<Opening> {
    let reason = form.auto_closed_reason.as_deref();
    let reason = reason.filter(|reason| !reason.is_empty());
    if !form.is_active && (reason.is_none() || is_closed_by_its_limits(reason)) {
        return None;
    }
    let is_reached = |most: Option<i32>, count: i64| most.is_some_and(|most| count >= most.into());
    // Deciding on candidates never lifts the number taken: it goes first.
    let next = if is_reached(form.max_accepted_candidatures, taken) {
        (false, Some(ENOUGH_TAKEN))
    } else if is_reached(form.max_pending_candidatures, waiting) {
        (false, Some(ENOUGH_WAITING))
    } else {
        (true, None)
    };
    (next != (form.is_active, reason)).then_some(next)
}

/// Opens or closes the position after a candidate came, was decided on or removed, or
/// after a limit changed. What called it is done: a failure is only logged.
// Bot: `syncRecruitmentFormAvailability`.
pub async fn follow_candidatures(db: &ADb, form_id: &str) {
    match opened_or_closed(db, form_id).await {
        Ok(true) => panels::refresh(db, form_id).await,
        Ok(false) => {}
        Err(error) => tracing::error!(%error, form_id, "ouverture du poste non recalculée"),
    }
}

async fn opened_or_closed(db: &ADb, form_id: &str) -> Result<bool, DbErr> {
    let Some(form) = search!(form::Entity => Id eq form_id, IsRecruitment eq true)
        .first(db)
        .await?
    else {
        return Ok(false);
    };
    if form.max_pending_candidatures.is_none()
        && form.max_accepted_candidatures.is_none()
        && form.auto_closed_reason.is_none()
    {
        return Ok(false);
    }
    let waiting = how_many(db, form_id, CandidatureStatus::Pending);
    let taken = async {
        if form.accepted_cap_mode == COUNTS_ALL {
            how_many(db, form_id, CandidatureStatus::Approved).await
        } else {
            Ok(i64::from(form.accepted_count))
        }
    };
    let (waiting, taken) = tokio::try_join!(waiting, taken)?;
    let Some((is_active, reason)) = next_opening(&form, waiting, taken) else {
        return Ok(false);
    };
    // Someone who used the switch meanwhile keeps the last word.
    let changes = form::ActiveModel {
        is_active: Set(is_active),
        auto_closed_reason: Set(reason.map(String::from)),
        ..Default::default()
    };
    change_as_read(db, &form, changes).await
}

async fn how_many(db: &ADb, form_id: &str, status: CandidatureStatus) -> Result<i64, DbErr> {
    let count = search!(candidature::Entity => CustomFormId eq form_id, Status eq status)
        .count(db)
        .await?;
    Ok(i64::try_from(count).unwrap_or(i64::MAX))
}

/// Writes `changes` to a form whose switch is still as it was read; tells whether it was.
pub async fn change_as_read(
    db: &ADb,
    read: &form::Model,
    mut changes: form::ActiveModel,
) -> Result<bool, DbErr> {
    changes.updated_at = Set(base_database::db::now());
    let reason = match &read.auto_closed_reason {
        Some(reason) => form::Column::AutoClosedReason.eq(reason.as_str()),
        None => form::Column::AutoClosedReason.is_null(),
    };
    let changed = form::Entity::update_many()
        .set(changes)
        .filter(form::Column::Id.eq(read.id.as_str()))
        .filter(form::Column::IsActive.eq(read.is_active))
        .filter(reason)
        .exec(db)
        .await?;
    Ok(changed.rows_affected > 0)
}

/// One more candidate taken with this form, then whether it stays open.
// Bot: `recordAcceptedCandidature`.
pub async fn count_accepted(db: &ADb, form_id: &str) {
    let one_more = form::Entity::update_many()
        .col_expr(
            form::Column::AcceptedCount,
            sea_query::Expr::col(form::Column::AcceptedCount).add(1),
        )
        .filter(form::Column::Id.eq(form_id))
        .exec(db)
        .await;
    if let Err(error) = one_more {
        tracing::error!(%error, form_id, "recrue non comptée");
    }
    follow_candidatures(db, form_id).await;
}
