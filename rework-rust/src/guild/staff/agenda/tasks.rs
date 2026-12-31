//! `/api/dashboard/guilds/{guild_id}/tasks`: what the staff was given to do.
use std::ops::RangeInclusive;

use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use crate::{record_write, refused};
use base_bot::told::live_updates::{self, tell_pages};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{date, is_truthy};
use entities_team::{
    staff_member, staff_task as task,
    staff_task::{TaskPriority, TaskStatus},
};
use guild_core::{
    access::InGuild,
    network::{data_server, data_server_of},
    staff_rows::{StaffMember, Task, staff_by_id},
};
use guild_doing_lists::{
    finished_tasks::tell_finished,
    planning_tasks::{self, ToldTask, tell_of_task},
};
use guild_staff_file::stopped;

/// How long the planning may draw a task, in minutes.
const LENGTHS: RangeInclusive<i32> = 15..=1440;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Asked {
    /// Only the tasks of this member of the staff.
    assignee_id: String,
}

/// A task with who does it and who gave it.
#[derive(Serialize)]
struct TaskInFull<'a> {
    #[serde(flatten)]
    task: Task<'a>,
    assignee: Option<StaffMember<'a>>,
    creator: Option<StaffMember<'a>>,
}

impl<'a> TaskInFull<'a> {
    fn of(task: &'a task::Model, staff: &'a HashMap<String, staff_member::Model>) -> Self {
        Self {
            task: task.into(),
            assignee: staff.get(&task.assignee_id).map(StaffMember::from),
            creator: staff.get(&task.creator_id).map(StaffMember::from),
        }
    }
}

#[derive(Serialize)]
struct TasksAnswer<'a> {
    tasks: Vec<TaskInFull<'a>>,
}

#[derive(Serialize)]
struct TaskAnswer<'a> {
    task: TaskInFull<'a>,
}

/// `GET /tasks?assigneeId=`: the tasks of the staff, the soonest due first,
/// with who does each and who gave it.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let mut tasks = search!(task::Entity => GuildId eq data_id, asc DueDate);
    if !asked.assignee_id.is_empty() {
        tasks = tasks.filter(task::Column::AssigneeId.eq(asked.assignee_id.as_str()));
    }
    let tasks = tasks.all(db).await?;
    let people = tasks
        .iter()
        .flat_map(|task| [task.assignee_id.as_str(), task.creator_id.as_str()]);
    let staff = staff_by_id(db, people).await?;

    let tasks = tasks
        .iter()
        .map(|task| TaskInFull::of(task, &staff))
        .collect();
    Ok(Json(TasksAnswer { tasks }).into_response())
}

/// `POST /tasks`: `{ title, assigneeId?, description?, priority?, dueDate? }`. For
/// administrators who are in the staff.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let sent_text = |name: &str| {
        let sent = sent.get(name).and_then(Value::as_str);
        sent.filter(|sent| !sent.is_empty())
    };
    let Some(title) = sent_text("title") else {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.staff_task_incomplete",
        ));
    };
    let of_wrong_kind = || refused(StatusCode::BAD_REQUEST, "api.task_value_invalid");
    let priority = match sent_text("priority") {
        Some(priority) => priority.parse().map_err(|_| of_wrong_kind())?,
        None => TaskPriority::Medium,
    };
    let due_date = match sent.get("dueDate").filter(|due| is_truthy(due)) {
        Some(due) => Some(date(due).ok_or_else(of_wrong_kind)?),
        None => None,
    };
    let staff_data_id = data_server_of(db, &member.guild_id, staff_member::Entity).await;
    let staff_of = |column: staff_member::Column, named: &str| {
        search!(staff_member::Entity => GuildId eq staff_data_id.as_str(), asc CreatedAt)
            .filter(column.eq(named))
    };
    let creator_id = member.session.user_id.as_str();
    let creator = staff_of(staff_member::Column::UserId, creator_id).first(db);
    let assignee = async {
        match sent_text("assigneeId") {
            Some(id) => staff_of(staff_member::Column::Id, id).first(db).await,
            None => Ok(None),
        }
    };
    let (creator, assignee) = tokio::try_join!(creator, assignee)?;
    let creator = creator.ok_or_else(|| stopped("api.staff_task_creator_not_staff"))?;
    let assignee = match (assignee, sent_text("assigneeId")) {
        (Some(assignee), _) => assignee,
        (None, Some(_)) => return Err(stopped("api.staff_task_assignee_not_found")),
        // Given to nobody, it goes to who writes it.
        (None, None) => creator.clone(),
    };
    let task = task::ActiveModel {
        guild_id: Set(data_server(db, &member.guild_id).await),
        title: Set(title.to_string()),
        description: Set(sent_text("description").map(str::to_string)),
        priority: Set(priority),
        due_date: Set(due_date),
        assignee_id: Set(assignee.id.clone()),
        creator_id: Set(creator.id.clone()),
        status: Set(TaskStatus::Pending),
        ..Default::default()
    }
    .insert(db)
    .await?;

    let told = ToldTask {
        id: &task.id,
        title: &task.title,
        priority: task.priority.clone(),
        actor_id: &creator.user_id,
    };
    tell_of_task(db, &member, &assignee.user_id, told).await;
    let details = format!("Tâche \"{title}\" créée pour {}", assignee.id);
    record_write(&engine, &member, "Création tâche", &details).await;
    tell_pages(&member.guild_id, live_updates::PLANNING);
    let staff = [creator, assignee].map(|person| (person.id.clone(), person));
    let staff = HashMap::from(staff);
    let task = TaskInFull::of(&task, &staff);
    Ok((StatusCode::CREATED, Json(TaskAnswer { task })).into_response())
}

#[derive(Deserialize)]
pub struct TaskInPath {
    task_id: String,
}

/// What the page sends of a task. A field left out, or an empty one that a
/// task can't do without, keeps what it had; `None` for a value of the wrong
/// kind.
fn changes_in(sent: &Value) -> Option<task::ActiveModel> {
    let of = |name: &str| sent.get(name).filter(|sent| is_truthy(sent));
    let mut changes = task::ActiveModel {
        ..Default::default()
    };
    if let Some(title) = of("title") {
        changes.title = Set(title.as_str()?.to_string());
    }
    match sent.get("description") {
        None => {}
        Some(Value::Null) => changes.description = Set(None),
        Some(text) => changes.description = Set(Some(text.as_str()?.to_string())),
    }
    if let Some(status) = of("status") {
        changes.status = Set(status.as_str()?.parse().ok()?);
    }
    if let Some(priority) = of("priority") {
        changes.priority = Set(priority.as_str()?.parse().ok()?);
    }
    if let Some(due) = sent.get("dueDate") {
        let due = is_truthy(due).then_some(due);
        changes.due_date = Set(match due {
            Some(due) => Some(date(due)?),
            None => None,
        });
    }
    if let Some(minutes) = sent.get("durationMinutes") {
        changes.duration_minutes = Set(Some(i32::try_from(minutes.as_i64()?).ok()?));
    }
    if let Some(assignee_id) = of("assigneeId") {
        changes.assignee_id = Set(assignee_id.as_str()?.to_string());
    }
    Some(changes)
}

/// `PATCH /tasks/{task_id}`: `{ title?, description?, status?, priority?,
/// dueDate?, durationMinutes?, assigneeId? }`. The card of a list the task belongs to follows.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(TaskInPath { task_id }): Path<TaskInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let before = search!(task::Entity => Id eq task_id.as_str(), GuildId eq data_id)
        .first(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.task_not_found"))?;
    let mut changes = changes_in(&sent)
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.task_value_invalid"))?;
    if let Set(Some(minutes)) = &changes.duration_minutes
        && !LENGTHS.contains(minutes)
    {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.task_duration_invalid",
        ));
    }
    if let Set(assignee_id) = &changes.assignee_id {
        let staff_data_id = data_server_of(db, &member.guild_id, staff_member::Entity).await;
        let in_staff = search!(staff_member::Entity =>
            Id eq assignee_id.as_str(), GuildId eq staff_data_id)
        .count(db)
        .await?;
        if in_staff == 0 {
            return Err(refused(
                StatusCode::BAD_REQUEST,
                "api.list_assignee_not_staff",
            ));
        }
    }
    changes.id = Set(task_id);
    let transaction = db.begin().await?;
    let task = changes.update(&transaction).await?;
    planning_tasks::follow_task(&transaction, &task).await?;
    transaction.commit().await?;
    if before.status != TaskStatus::Completed {
        tell_finished(db, std::slice::from_ref(&task.id)).await;
    }

    let people = [task.assignee_id.as_str(), task.creator_id.as_str()];
    let staff = staff_by_id(db, people.into_iter()).await?;
    let status = task.status.db_value();
    let details = format!("Tâche {} mise à jour. Statut: {status}", task.id);
    record_write(&engine, &member, "Mise à jour tâche", &details).await;
    tell_pages(&member.guild_id, live_updates::PLANNING);
    let task = TaskInFull::of(&task, &staff);
    Ok(Json(TaskAnswer { task }).into_response())
}

/// `DELETE /tasks/{task_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(TaskInPath { task_id }): Path<TaskInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let removed = task::Entity::delete_many()
        .filter(task::Column::Id.eq(task_id.as_str()))
        .filter(task::Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        return Err(refused(StatusCode::NOT_FOUND, "api.task_not_found"));
    }

    let details = format!("Tâche {task_id} supprimée");
    record_write(&engine, &member, "Suppression tâche", &details).await;
    tell_pages(&member.guild_id, live_updates::PLANNING);
    Ok(Json(json!({ "ok": true })).into_response())
}
