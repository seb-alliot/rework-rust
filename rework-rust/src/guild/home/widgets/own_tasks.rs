//! « Mes tâches »: what the reader still has to do for the staff.
use runique::prelude::*;
use runique::sea_orm::Condition;
use sea_query::{NullOrdering, Order};

use super::{Reading, Section, count};
use base_database::{data_server::data_server_of, db::now};
use base_writing::format::IsoDate;
use entities_team::{
    staff_member,
    staff_task::{Column, Entity, TaskPriority, TaskStatus},
};

const MOST_SHOWN: u64 = 3;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListedNext {
    id: String,
    title: String,
    due_at: Option<IsoDate>,
    priority: &'static str,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OwnTasks {
    is_staff: bool,
    open: i64,
    overdue: i64,
    next: Vec<ListedNext>,
}

pub(super) async fn read(reading: &Reading<'_>, user_id: &str) -> Section<OwnTasks> {
    let db = &reading.engine.db;
    let staff_data_id = data_server_of(db, reading.guild_id, staff_member::Entity).await;
    let staff_id: Option<String> = search!(staff_member::Entity =>
        GuildId eq staff_data_id, UserId eq user_id)
    .into_select()
    .select_only()
    .column(staff_member::Column::Id)
    .into_tuple()
    .one(db)
    .await?;
    let Some(staff_id) = staff_id else {
        return Ok(OwnTasks::default());
    };

    let unfinished = Condition::all()
        .add(Column::GuildId.eq(reading.data_id))
        .add(Column::AssigneeId.eq(staff_id))
        .add(Column::Status.ne(TaskStatus::Completed));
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
    let next = next
        .into_iter()
        .map(|(id, title, due, priority)| ListedNext {
            id,
            title,
            due_at: due.map(IsoDate),
            priority: priority.db_value(),
        })
        .collect();
    Ok(OwnTasks {
        is_staff: true,
        open,
        overdue,
        next,
    })
}
