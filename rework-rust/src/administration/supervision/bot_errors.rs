//! `/api/admin/errors`: the errors the bot didn't expect.
//!
//! The same failure comes back at every message: they are read by group (same
//! text, same source), then one by one inside a group. A group is named by one
//! of its lines, its text being too long for an address.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::{Condition, Order};

use base_database::whole_row::whole_row;
use base_web::response::Failure;
use base_writing::format::iso_date;
use bot_administrators::{Admin, Decision, rows_after};
use entities_kotbo_admin::bot_error_log::{Column, Entity};

const MOST_GROUPS: u64 = 100;
const USUAL_PAGE: usize = 50;
const LARGEST_PAGE: usize = 100;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    /// `groups` for the groups instead of the errors.
    view: String,
    /// One line of the group; the whole journal without it.
    group: Option<String>,
    /// The last error of the page before.
    cursor: String,
    limit: String,
}

struct Group {
    message: String,
    source: Option<String>,
}

impl Asked {
    /// The group asked for, `None` for the whole journal. One purged since is
    /// refused, and so is an empty one: it must never mean the whole journal.
    async fn group(&self, db: &ADb) -> Result<Option<Group>, Failure> {
        let Some(id) = &self.group else {
            return Ok(None);
        };
        let found = Entity::find()
            .select_only()
            .columns([Column::Message, Column::Source])
            .filter(Column::Id.eq(id.as_str()))
            .into_tuple::<(String, Option<String>)>()
            .one(db)
            .await?;
        let Some((message, source)) = found else {
            let why = t("api.error_group_not_found");
            return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
        };
        Ok(Some(Group { message, source }))
    }
}

/// The lines of `group`, or all of them.
fn lines_of(group: Option<&Group>) -> Condition {
    let Some(group) = group else {
        return Condition::all();
    };
    Condition::all()
        .add(Column::Message.eq(group.message.as_str()))
        .add(match &group.source {
            Some(source) => Column::Source.eq(source.as_str()),
            None => Column::Source.is_null(),
        })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorsAnswer<'a> {
    pub errors: Vec<Value>,
    pub next_cursor: Option<&'a String>,
}

#[derive(Serialize)]
pub struct GroupsAnswer {
    pub groups: Vec<ListedGroup>,
}

/// `GET /api/admin/errors`: the groups, or the errors of one, the latest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let group = asked.group(db).await?;
    if asked.view == "groups" {
        let groups = groups(db).await?;
        return Ok(Json(GroupsAnswer { groups }).into_response());
    }

    let mut lines = Entity::find().filter(lines_of(group.as_ref()));
    if !asked.cursor.is_empty() {
        let Some(after) =
            rows_after::<Entity>(db, Column::CreatedAt, Column::Id, &asked.cursor).await?
        else {
            return Ok(Json(json!({ "errors": [], "nextCursor": null })).into_response());
        };
        lines = lines.filter(after);
    }
    let page = asked.limit.trim().parse::<usize>().ok();
    let page = page.filter(|page| *page > 0).unwrap_or(USUAL_PAGE);
    let page = Ord::min(page, LARGEST_PAGE);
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
    let errors: Vec<Value> = lines.iter().map(whole_row).collect();
    Ok(Json(ErrorsAnswer {
        errors,
        next_cursor: next,
    })
    .into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedGroup {
    pub id: String,
    pub message: String,
    pub source: Option<String>,
    pub count: i64,
    pub first_at: String,
    pub last_at: String,
}

/// The groups, the latest to come back first.
async fn groups(db: &ADb) -> Result<Vec<ListedGroup>, DbErr> {
    type Row = (
        String,
        Option<String>,
        String,
        i64,
        NaiveDateTime,
        NaiveDateTime,
    );
    let groups: Vec<Row> = Entity::find()
        .select_only()
        .columns([Column::Message, Column::Source])
        .column_as(Column::Id.max(), "latest")
        .column_as(Column::Id.count(), "lines")
        .column_as(Column::CreatedAt.min(), "first_at")
        .column_as(Column::CreatedAt.max(), "last_at")
        .group_by(Column::Message)
        .group_by(Column::Source)
        .order_by(Column::CreatedAt.max(), Order::Desc)
        .order_by(Column::Id.max(), Order::Desc)
        .limit(MOST_GROUPS)
        .into_tuple()
        .all(db)
        .await?;
    Ok(groups
        .into_iter()
        .map(
            |(message, source, id, count, first_at, last_at)| ListedGroup {
                id,
                message,
                source,
                count,
                first_at: iso_date(&first_at),
                last_at: iso_date(&last_at),
            },
        )
        .collect())
}

#[derive(Serialize)]
pub struct SuccessAnswer {
    pub success: bool,
    pub count: u64,
}

/// `DELETE /api/admin/errors`: empties a group, or the whole journal.
pub async fn purge(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let group = asked.group(db).await?;
    let purged = Entity::delete_many()
        .filter(lines_of(group.as_ref()))
        .exec(db)
        .await?;
    let count = purged.rows_affected;

    let (summary, metadata) = match &group {
        Some(Group { message, source }) => (
            format!("Groupe d'erreurs purgé ({count} entrées) : {message}"),
            json!({ "count": count, "group": { "message": message, "source": source } }),
        ),
        None => (
            format!("Journal d'erreurs purgé ({count} entrées)"),
            json!({ "count": count }),
        ),
    };
    let decision = Decision {
        action: "errors.purge",
        summary,
        metadata: Some(metadata),
        ..Default::default()
    };
    admin.log(db, decision).await;
    Ok(Json(SuccessAnswer {
        success: true,
        count,
    })
    .into_response())
}
