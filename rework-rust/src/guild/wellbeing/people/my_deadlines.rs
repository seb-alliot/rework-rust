//! `GET /wellbeing/agenda`: what the member has to do within a week for the
//! cell, late things included: a link and a date, never a title.
use runique::chrono::TimeDelta;
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;
use runique::sea_orm::{Condition, JoinType, RelationDef};
use runique::{prelude::*, utils::aliases::ADb};

use crate::{CLOSED, Cell};
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_support::{wellbeing_case as case, wellbeing_case_task as task};
use guild_core::access::InGuild;

const DAYS: i64 = 7;

#[derive(Serialize)]
pub struct ItemsAnswer<'a> {
    pub items: Vec<ListedItem<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedItem<'a> {
    pub case_id: &'a str,
    pub kind: &'a str,
    pub due_at: IsoDate,
    pub overdue: bool,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter(db, member).await?;
    if !cell.is_in_team {
        return Ok(Json(json!({ "items": [] })).into_response());
    }
    let now = now();
    let end = now + TimeDelta::days(DAYS);
    let (reviews, tasks) = tokio::try_join!(reviews(db, &cell, end), tasks(db, &cell, end))?;
    let reviews = reviews.into_iter().map(|(id, due)| (id, "review", due));
    let tasks = tasks.into_iter().map(|(id, due)| (id, "task", due));
    let mut items: Vec<(String, &str, NaiveDateTime)> = reviews.chain(tasks).collect();
    items.sort_by_key(|(.., due)| *due);
    let items: Vec<_> = items
        .iter()
        .map(|(case_id, kind, due)| ListedItem {
            case_id,
            kind,
            due_at: IsoDate(*due),
            overdue: *due < now,
        })
        .collect();
    Ok(Json(ItemsAnswer { items }).into_response())
}

/// The cases the member follows, to look at again before `end`.
async fn reviews(
    db: &ADb,
    cell: &Cell,
    end: NaiveDateTime,
) -> Result<Vec<(String, NaiveDateTime)>, DbErr> {
    case::Entity::find()
        .select_only()
        .columns([case::Column::Id, case::Column::ReviewAt])
        .filter(cell.visible_cases())
        .filter(case::Column::Status.ne(CLOSED))
        .filter(case::Column::AssigneeId.eq(cell.user_id()))
        .filter(case::Column::ReviewAt.lte(end))
        .into_tuple()
        .all(db)
        .await
}

/// Their tasks to do before `end`: one given to nobody goes to who follows the
/// case.
async fn tasks(
    db: &ADb,
    cell: &Cell,
    end: NaiveDateTime,
) -> Result<Vec<(String, NaiveDateTime)>, DbErr> {
    let to_case: RelationDef = task::Entity::belongs_to(case::Entity)
        .from(task::Column::CaseId)
        .to(case::Column::Id)
        .into();
    let left_to_them = Condition::all()
        .add(task::Column::AssigneeId.is_null())
        .add(case::Column::AssigneeId.eq(cell.user_id()));
    let theirs = Condition::any()
        .add(task::Column::AssigneeId.eq(cell.user_id()))
        .add(left_to_them);
    task::Entity::find()
        .select_only()
        .columns([task::Column::CaseId, task::Column::DueAt])
        .join(JoinType::InnerJoin, to_case)
        .filter(cell.visible_cases())
        .filter(case::Column::Status.ne(CLOSED))
        .filter(task::Column::DoneAt.is_null())
        .filter(task::Column::DueAt.lte(end))
        .filter(theirs)
        .into_tuple()
        .all(db)
        .await
}
