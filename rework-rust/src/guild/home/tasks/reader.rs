//! What waits for the reader alone: their sanctions without a report, their
//! tasks, and the polls they haven't voted in.
use runique::prelude::*;
use runique::sea_orm::{PaginatorTrait, QueryTrait};
use sea_query::{ExprTrait, NullOrdering, Order};

use super::{
    LONGEST_TITLE, OfReader, PREVIEWS, Preview, Severity, Subject, Task, queues::without_report,
    shortened,
};
use base_database::db::now;
use entities_sanctions::sanction;
use entities_team::{
    staff_member, staff_poll as poll, staff_poll::PollStatus, staff_poll_vote as vote,
    staff_task as task, staff_task::TaskStatus,
};
use guild_core::{features::sections::Sections, network::data_server_of};

const MOST_TASKS: u64 = 50;
const MOST_POLLS: u64 = 20;

/// An identifier, a title, and when it is due.
type Due = (String, String, Option<NaiveDateTime>);

pub(super) async fn waiting(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    user_id: &str,
    sections: &Sections,
) -> Result<OfReader, DbErr> {
    let now = now();
    let staff_data_id = data_server_of(db, guild_id, staff_member::Entity).await;
    let staff_id: Option<String> = search!(staff_member::Entity =>
        GuildId eq staff_data_id, UserId eq user_id)
    .into_select()
    .select_only()
    .column(staff_member::Column::Id)
    .into_tuple()
    .one(db)
    .await?;
    let staff_id_when = |module: &str| staff_id.as_deref().filter(|_| !sections.is_off(module));

    let reports = async {
        if sections.is_off("sanctions") {
            return Ok(0);
        }
        let sanction_data_id = data_server_of(db, guild_id, sanction::Entity).await;
        without_report(&sanction_data_id, now)
            .filter(sanction::Column::ModeratorUserId.eq(user_id))
            .count(db)
            .await
    };
    let tasks = async {
        match staff_id_when("absences") {
            Some(staff_id) => their_tasks(db, data_id, staff_id).await,
            None => Ok(Vec::new()),
        }
    };
    let polls = async {
        match staff_id_when("polls") {
            Some(staff_id) => polls_to_vote_in(db, data_id, staff_id).await,
            None => Ok(Vec::new()),
        }
    };
    let (reports, tasks, polls) = tokio::try_join!(reports, tasks, polls)?;

    let is_late = tasks
        .iter()
        .any(|(_, _, due)| due.is_some_and(|due| due < now));
    let severity = if is_late {
        Severity::Warning
    } else {
        Severity::Info
    };
    let tasks = task_for_waiting(Subject::StaffTasksMine, severity, "/planning/task", tasks);
    let polls = task_for_waiting(
        Subject::PollsUnvoted,
        Severity::Info,
        "/staff-management/polls",
        polls,
    );
    Ok(OfReader {
        reports_mine: i64::try_from(reports).unwrap_or(i64::MAX),
        tasks: tasks.into_iter().chain(polls).collect(),
    })
}

/// Nothing for an empty list.
fn task_for_waiting(
    key: Subject,
    severity: Severity,
    href: &str,
    waiting: Vec<Due>,
) -> Option<Task> {
    let count = i64::try_from(waiting.len()).unwrap_or(i64::MAX);
    (count > 0).then(|| Task {
        key,
        severity,
        count,
        mine: Some(count),
        oldest_at: None,
        href: href.to_string(),
        preview: waiting
            .into_iter()
            .take(PREVIEWS)
            .map(|(id, title, due)| {
                Preview::new(id, shortened(&title, LONGEST_TITLE), due.as_ref())
            })
            .collect(),
    })
}

/// The tasks they haven't finished, the most pressing first.
async fn their_tasks(db: &ADb, data_id: &str, staff_id: &str) -> Result<Vec<Due>, DbErr> {
    use task::{Column, Entity};
    Entity::find()
        .select_only()
        .columns([Column::Id, Column::Title, Column::DueDate])
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::AssigneeId.eq(staff_id))
        .filter(Column::Status.ne(TaskStatus::Completed))
        .order_by_with_nulls(Column::DueDate, Order::Asc, NullOrdering::Last)
        .order_by_asc(Column::CreatedAt)
        .limit(MOST_TASKS)
        .into_tuple()
        .all(db)
        .await
}

/// The open polls without their vote, those that close first ahead.
async fn polls_to_vote_in(db: &ADb, data_id: &str, staff_id: &str) -> Result<Vec<Due>, DbErr> {
    use poll::{Column, Entity};
    let their_votes = vote::Entity::find()
        .select_only()
        .column(vote::Column::Id)
        .filter(Expr::col((vote::Entity, vote::Column::PollId)).equals((Entity, Column::Id)))
        .filter(vote::Column::StaffUserId.eq(staff_id))
        .into_query();
    Entity::find()
        .select_only()
        .columns([Column::Id, Column::Title, Column::ClosesAt])
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(PollStatus::Open))
        .filter(Expr::not_exists(their_votes))
        .order_by_with_nulls(Column::ClosesAt, Order::Asc, NullOrdering::Last)
        .order_by_asc(Column::CreatedAt)
        .limit(MOST_POLLS)
        .into_tuple()
        .all(db)
        .await
}
