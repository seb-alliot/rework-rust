//! `PATCH /wellbeing/cases/{case_id}`: how a case goes on. Only the fields sent change,
//! and each change is a line of its history.
use runique::chrono::TimeDelta;
use runique::prelude::serde_json::Value;
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use super::{
    CaseInPath,
    case_record::{Changed, add_changes, locked_whole},
    crisis,
    whole_case::case_answer,
};
use crate::{
    CLOSED, Cell, Place, listed, refused,
    setup::customization::{Labeled, board_columns, tags_of},
};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::{is_discord_id, iso_date, strings_in},
    sent_values::{cut_text, date_in, text},
};
use entities_support::wellbeing_case as case;
use guild_core::access::Own;

pub(super) const SEVERITIES: [&str; 4] = ["LOW", "NORMAL", "HIGH", "CRITICAL"];
const STATUSES: [&str; 3] = ["OPEN", "MONITORING", CLOSED];
/// How a case ends.
const REASONS: [&str; 4] = [RESOLVED, "REFERRED", "NO_FOLLOWUP", "DUPLICATE"];
/// The only end after which the cell asks for news.
const RESOLVED: &str = "RESOLVED";
/// How many days later, unless the owner chose otherwise.
const USUAL_FOLLOW_UP: i32 = 30;

/// The one of `known` that was sent.
pub(super) fn one_of(known: &[&'static str], sent: Option<&Value>) -> Option<&'static str> {
    let sent = sent?.as_str()?;
    known.iter().find(|name| **name == sent).copied()
}

/// The day to look at the case again: `None` when none was sent or when it isn't one,
/// `Some(None)` to take it off.
pub(super) fn review_day(sent: Option<&Value>) -> Option<Option<NaiveDateTime>> {
    let sent = sent?;
    if sent.is_null() || sent.as_str() == Some("") {
        return Some(None);
    }
    date_in(cut_text(text(Some(sent)), 40)).map(Some)
}

/// The tags sent that the cell has, each one once.
pub(super) fn known_tags(cell: &Cell, sent: Option<&Value>) -> Vec<String> {
    let known = tags_of(cell.config.as_ref());
    let mut tags: Vec<String> = Vec::new();
    for id in strings_in(sent.unwrap_or(&Value::Null)) {
        if known.iter().any(|tag| tag.id == id) && !tags.iter().any(|tag| tag == id) {
            tags.push(id.to_owned());
        }
    }
    tags
}

fn bad_request(why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, why)
}

/// `{ status?, severity?, assigneeId?, reviewAt?, closedReason?, stage?, tagIds? }`.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CaseInPath { case_id }): Path<CaseInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;
    let assignee = sent.get("assigneeId");
    let assignee = assignee.map(|id| cut_text(text(Some(id)), 20));
    // Discord is asked before the case is locked.
    let is_follower = match assignee.filter(|id| !id.is_empty()) {
        Some(id) => is_discord_id(id) && cell.has_in_team(id).await?,
        None => true,
    };

    let transaction = db.begin().await?;
    let before = locked_whole(&transaction, &cell, &case_id, Place::Desk).await?;
    if !is_follower {
        return Err(bad_request("api.wellbeing_assignee_not_in_cell"));
    }
    if assignee.is_some_and(|id| !id.is_empty() && before.subject_user_id.as_deref() == Some(id)) {
        return Err(bad_request("api.wellbeing_task_assignee_is_subject"));
    }

    let (mut changes, lines) = changes_of(&cell, &before, assignee, &sent)?;
    if lines.is_empty() {
        transaction.rollback().await?;
        return case_answer(db, &case_id, StatusCode::OK, None).await;
    }
    changes.id = Set(case_id.clone());
    changes.last_activity_at = Set(now());
    let after = changes.update(&transaction).await?;
    add_changes(&transaction, &cell, &case_id, &lines).await?;
    crisis::apply_if_due(&transaction, &cell, &after, Some(&before.severity)).await?;
    transaction.commit().await?;

    let new_assignee = lines.into_iter().find(|(kind, ..)| *kind == "ASSIGNEE");
    let new_assignee = new_assignee.and_then(|(_, _, to)| to);
    cell.tell_case_change(db, "modifié", new_assignee.into_iter().collect());
    case_answer(db, &case_id, StatusCode::OK, None).await
}

/// What `sent` writes on the case, and the lines it adds to its history.
// Bot: wellbeingCasePolicy.ts, `caseChangeEvents`.
fn changes_of(
    cell: &Cell,
    before: &case::Model,
    assignee: Option<&str>,
    sent: &Value,
) -> Result<(case::ActiveModel, Vec<Changed>), Failure> {
    let mut changes = <case::ActiveModel as Default>::default();
    let mut lines: Vec<Changed> = Vec::new();
    let mut note = |kind, from: Option<String>, to: Option<String>| {
        let differs = from != to;
        if differs {
            lines.push((kind, from, to));
        }
        differs
    };

    let status = one_of(&STATUSES, sent.get("status"));
    if let Some(status) = status {
        changes.status = Set(status.to_owned());
        note("STATUS", Some(before.status.clone()), Some(status.into()));
    }
    if let Some(severity) = one_of(&SEVERITIES, sent.get("severity")) {
        changes.severity = Set(severity.to_owned());
        note(
            "SEVERITY",
            Some(before.severity.clone()),
            Some(severity.into()),
        );
    }
    if let Some(assignee) = assignee {
        let assignee = (!assignee.is_empty()).then(|| assignee.to_owned());
        changes.assignee_id = Set(assignee.clone());
        note("ASSIGNEE", before.assignee_id.clone(), assignee);
    }
    if let Some(review_at) = review_day(sent.get("reviewAt")) {
        changes.review_at = Set(review_at);
        let days = [before.review_at, review_at];
        let [from, to] = days.map(|day| day.as_ref().map(iso_date));
        if note("REVIEW", from, to) {
            // A new day is reminded of again.
            changes.review_reminded_at = Set(None);
        }
    }

    let columns = board_columns(cell.config.as_ref());
    let status_after = status.unwrap_or(&before.status);
    if let Some(stage) = stage_after(before, sent.get("stage"), status_after, &columns)? {
        let name = |id: Option<&str>| id.and_then(|id| label_of(&columns, id));
        // Written even when both columns are gone, and with them their names.
        lines.push((
            "STAGE",
            name(before.stage.as_deref()),
            name(stage.as_deref()),
        ));
        changes.stage = Set(stage);
    }

    // Closing keeps why, opening again forgets it.
    if status == Some(CLOSED) && before.status != CLOSED {
        let reason = one_of(&REASONS, sent.get("closedReason"));
        if let Some(reason) = reason {
            lines.push(("CLOSED_REASON", None, Some(reason.to_owned())));
        }
        changes.closed_reason = Set(reason.map(str::to_owned));
        changes.follow_up_at = Set(news_day(cell, reason));
        changes.follow_up_sent_at = Set(None);
    } else if status.is_some_and(|status| status != CLOSED) {
        changes.closed_reason = Set(None);
        changes.follow_up_at = Set(None);
        changes.follow_up_sent_at = Set(None);
    }

    if let Some(picked) = sent.get("tagIds") {
        let (from, to) = (listed(&before.tag_ids), known_tags(cell, Some(picked)));
        if from != to.as_slice() {
            // The history keeps their names.
            lines.push(("TAGS", tag_names(cell, from), tag_names(cell, &to)));
            changes.tag_ids = Set(Some(to));
        }
    }
    Ok((changes, lines))
}

/// The column the case goes to; `None` when it stays where it is.
// Bot: wellbeingBoardPolicy.ts, `stageChange`.
fn stage_after(
    before: &case::Model,
    sent: Option<&Value>,
    status: &str,
    columns: &[Labeled<'_>],
) -> Result<Option<Option<String>>, Failure> {
    let current = before.stage.as_deref().filter(|stage| !stage.is_empty());
    let asked = sent.map(|stage| cut_text(text(Some(stage)), 32));
    match asked {
        // Closed, a case leaves its column.
        None if status != CLOSED => Ok(None),
        None | Some("") => Ok(current.map(|_| None)),
        Some(id) if label_of(columns, id).is_none() => {
            Err(bad_request("api.wellbeing_column_gone"))
        }
        Some(_) if status == CLOSED => Err(bad_request("api.wellbeing_case_closed_no_stage")),
        Some(id) => Ok((current != Some(id)).then(|| Some(id.to_owned()))),
    }
}

fn label_of(items: &[Labeled<'_>], id: &str) -> Option<String> {
    let found = items.iter().find(|item| item.id == id)?;
    Some(found.label.to_owned())
}

/// The names of the tags `ids`, those the cell removed left out.
fn tag_names(cell: &Cell, ids: &[String]) -> Option<String> {
    let known = tags_of(cell.config.as_ref());
    let names: Vec<String> = ids.iter().filter_map(|id| label_of(&known, id)).collect();
    (!names.is_empty()).then(|| names.join(", "))
}

/// When the cell asks the person for news, for a case that ends now for `reason`.
fn news_day(cell: &Cell, reason: Option<&str>) -> Option<NaiveDateTime> {
    let config = cell.config.as_ref();
    let days = config.map_or(USUAL_FOLLOW_UP, |config| config.follow_up_days);
    (reason == Some(RESOLVED) && days > 0).then(|| now() + TimeDelta::days(days.into()))
}
