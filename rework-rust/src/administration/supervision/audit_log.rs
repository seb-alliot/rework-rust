//! `/api/admin/audit`: what the administrators did, on every server.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{db::sql_dialect::like_pattern, prelude::*};
use sea_orm::{Condition, Order};

use crate::{Admin, rows_after};
use base::common::{
    database::{db::now, whole_row::whole_row},
    web::response::Failure,
};
use entities_kotbo_admin::admin_audit_log::{Column, Entity};

const USUAL_PAGE: f64 = 50.0;
const LARGEST_PAGE: f64 = 200.0;
const MOST_ACTIONS: u64 = 60;

/// Which lines to show. An empty field asks for nothing, nor does a number
/// that isn't one.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Asked {
    action: String,
    actor_id: String,
    target_id: String,
    /// `OK` or `FAILED`.
    outcome: String,
    search: String,
    since_hours: String,
    limit: String,
    /// The last line of the page before.
    cursor: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntriesAnswer<'a> {
    pub entries: Vec<Value>,
    pub next_cursor: Option<&'a String>,
}

/// `GET /api/admin/audit`: the latest first, a page at a time.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let mut lines = Entity::find();
    for (column, wanted) in [
        (Column::Action, &asked.action),
        (Column::ActorId, &asked.actor_id),
        (Column::TargetId, &asked.target_id),
    ] {
        if !wanted.is_empty() {
            lines = lines.filter(column.eq(wanted.as_str()));
        }
    }
    if ["OK", "FAILED"].contains(&asked.outcome.as_str()) {
        lines = lines.filter(Column::Outcome.eq(asked.outcome.as_str()));
    }
    let hours = asked.since_hours.trim().parse::<f64>();
    if let Some(hours) = hours.ok().filter(|hours| hours.is_finite() && *hours > 0.0) {
        // Further back than dates go: every line.
        let since = chrono::TimeDelta::try_milliseconds((hours * 3_600_000.0) as i64)
            .and_then(|length| now().checked_sub_signed(length));
        if let Some(since) = since {
            lines = lines.filter(Column::CreatedAt.gte(since));
        }
    }
    if !asked.search.is_empty() {
        let like = like_pattern("%", &asked.search, "%");
        lines = lines.filter(
            Condition::any()
                .add(Column::Summary.ilike(like.clone()))
                .add(Column::Action.ilike(like.clone()))
                .add(Column::ActorName.ilike(like.clone()))
                .add(Column::TargetId.like(like)),
        );
    }
    if !asked.cursor.is_empty() {
        let Some(after) =
            rows_after::<Entity>(db, Column::CreatedAt, Column::Id, &asked.cursor).await?
        else {
            return Ok(Json(json!({ "entries": [], "nextCursor": null })).into_response());
        };
        lines = lines.filter(after);
    }

    let page = asked.limit.trim().parse::<f64>().ok();
    let page = page.filter(|page| !page.is_nan() && *page != 0.0);
    let page = page.unwrap_or(USUAL_PAGE).clamp(1.0, LARGEST_PAGE) as usize;
    // One more than the page tells whether there is a next one.
    let mut lines = lines
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .limit(page as u64 + 1)
        .all(db)
        .await?;
    let has_more = lines.len() > page;
    lines.truncate(page);
    let next = lines.last().filter(|_| has_more).map(|line| &line.id);
    let entries: Vec<Value> = lines.iter().map(whole_row).collect();
    Ok(Json(EntriesAnswer {
        entries,
        next_cursor: next,
    })
    .into_response())
}

#[derive(Serialize)]
pub struct ActionsAnswer {
    pub actions: Vec<ListedAction>,
}

#[derive(Serialize)]
pub struct ListedAction {
    pub action: String,
    pub count: i64,
}

/// `GET /api/admin/audit/actions`: the actions the journal holds, the most
/// frequent first, for the filter of the page.
pub async fn read_actions(
    Extension(engine): Extension<AEngine>,
    _: Admin,
) -> Result<Response, Failure> {
    let actions: Vec<(String, i64)> = Entity::find()
        .select_only()
        .column(Column::Action)
        .column_as(Column::Action.count(), "lines")
        .group_by(Column::Action)
        .order_by(Column::Action.count(), Order::Desc)
        .order_by_asc(Column::Action)
        .limit(MOST_ACTIONS)
        .into_tuple()
        .all(&engine.db)
        .await?;
    let actions: Vec<_> = actions
        .into_iter()
        .map(|(action, count)| ListedAction { action, count })
        .collect();
    Ok(Json(ActionsAnswer { actions }).into_response())
}
