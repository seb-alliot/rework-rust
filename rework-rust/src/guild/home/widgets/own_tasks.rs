//! « Mes tâches »: what the reader still has to do for the staff.
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;
use runique::prelude::*;
use sea_orm::Condition;
use sea_query::{Asterisk, Func, NullOrdering, Order};

use super::{Reading, Section};
use base::common::{database::db::now, writing::format::iso_date};
use entities_team::{
    staff_member,
    staff_task::{Column, Entity, TaskPriority, TaskStatus},
};

const MOST_SHOWN: u64 = 3;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedNext<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub due_at: Option<String>,
    pub priority: &'a str,
}

pub(super) async fn read(reading: &Reading<'_>, user_id: &str) -> Section {
    let db = &reading.engine.db;
    let staff_id: Option<String> = staff_member::Entity::find()
        .select_only()
        .column(staff_member::Column::Id)
        .filter(staff_member::Column::GuildId.eq(reading.data_id))
        .filter(staff_member::Column::UserId.eq(user_id))
        .into_tuple()
        .one(db)
        .await?;
    let Some(staff_id) = staff_id else {
        return Ok(json!({ "isStaff": false, "open": 0, "overdue": 0, "next": [] }));
    };

    let unfinished = Condition::all()
        .add(Column::GuildId.eq(reading.data_id))
        .add(Column::AssigneeId.eq(staff_id))
        .add(Column::Status.ne(TaskStatus::Completed));
    let count = || Func::count(Expr::col(Asterisk));
    let is_late = Condition::all().add(Column::DueDate.lt(now()));
    let counts = Entity::find()
        .select_only()
        .expr_as(count(), "open")
        .expr_as(count().filter(is_late), "overdue")
        .filter(unfinished.clone())
        .into_tuple::<(i64, i64)>()
        .one(db);
    // Those without a date come after the others.
    let next = Entity::find()
        .select_only()
        .columns([Column::Id, Column::Title, Column::DueDate, Column::Priority])
        .filter(unfinished)
        .order_by_with_nulls(Column::DueDate, Order::Asc, NullOrdering::Last)
        .order_by_desc(Column::Priority)
        .limit(MOST_SHOWN)
        .into_tuple::<(String, String, Option<NaiveDateTime>, TaskPriority)>()
        .all(db);
    let (counts, next) = tokio::try_join!(counts, next)?;
    let (open, overdue) = counts.unwrap_or_default();
    let next: Vec<_> = next
        .iter()
        .map(|(id, title, due, priority)| ListedNext {
            id,
            title,
            due_at: due.as_ref().map(iso_date),
            priority: priority.db_value(),
        })
        .collect();
    Ok(json!({ "isStaff": true, "open": open, "overdue": overdue, "next": next }))
}
