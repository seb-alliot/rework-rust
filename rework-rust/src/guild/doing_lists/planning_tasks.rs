//! A card given to someone is a task of their planning: what changes on one
//! side (title, details, progress) follows on the other.
//!
//! The progress is read from the step of the card: a step marked as done is a
//! finished task, the first of the others a task not started, any other a task
//! under way.
use runique::prelude::serde_json::json;
use runique::prelude::*;
use runique::sea_orm::ActiveValue::Unchanged;

use base_database::db::now;
use entities_team::{
    doing_list_column as step, doing_list_item as card, staff_member, staff_task as task,
    staff_task::{TaskPriority, TaskStatus},
};
use guild_core::{access::InGuild, language};
use member_notifications::sending::{self, Notice, Severity};

/// The steps of a list, in their order.
pub async fn steps_of<C: ConnectionTrait>(
    db: &C,
    list_id: &str,
) -> Result<Vec<step::Model>, DbErr> {
    search!(step::Entity => ListId eq list_id, asc Position, asc CreatedAt)
        .into_select()
        .all(db)
        .await
}

/// How far the task of a card in `step_id` is; `steps` are in their order.
pub fn progress_in(steps: &[step::Model], step_id: &str) -> TaskStatus {
    if steps.iter().any(|step| step.id == step_id && step.is_done) {
        return TaskStatus::Completed;
    }
    let first_open = steps.iter().find(|step| !step.is_done);
    if first_open.is_some_and(|step| step.id == step_id) {
        TaskStatus::Pending
    } else {
        TaskStatus::InProgress
    }
}

/// The step for a card whose task is at `progress`; `None` leaves it where it
/// is.
pub fn step_for<'a>(steps: &'a [step::Model], progress: &TaskStatus) -> Option<&'a str> {
    let mut open = steps.iter().filter(|step| !step.is_done);
    let step = match progress {
        TaskStatus::Completed => steps.iter().find(|step| step.is_done),
        TaskStatus::Pending => open.next(),
        TaskStatus::InProgress => {
            let first = open.next();
            open.next().or(first)
        }
    };
    step.map(|step| step.id.as_str())
}

/// The priority of the task of a card: a card without one gives a usual task.
pub fn priority_of(card: &card::Model) -> TaskPriority {
    let priority = card
        .priority
        .as_deref()
        .and_then(|priority| priority.parse().ok());
    priority.unwrap_or(TaskPriority::Medium)
}

/// After the steps of a list changed (their order, the one marked as done, one
/// removed), brings the tasks of its cards to where their step says. Gives those it
/// finished, for `finished_tasks::tell_finished` once this is committed.
pub async fn follow_steps<C: ConnectionTrait>(db: &C, list_id: &str) -> Result<Vec<String>, DbErr> {
    let given = search!(card::Entity => ListId eq list_id, StaffTaskId not_null)
        .into_select()
        .select_only()
        .columns([card::Column::ColumnId, card::Column::StaffTaskId])
        .into_tuple::<(String, Option<String>)>()
        .all(db)
        .await?;
    if given.is_empty() {
        return Ok(Vec::new());
    }
    let steps = steps_of(db, list_id).await?;
    let tasks = task::Entity::find()
        .select_only()
        .columns([task::Column::Id, task::Column::Status])
        .filter(task::Column::Id.is_in(given.iter().filter_map(|(_, task)| task.as_deref())))
        .into_tuple::<(String, TaskStatus)>()
        .all(db)
        .await?;
    let mut step_of: HashMap<&str, &str> = HashMap::with_capacity(given.len());
    for (step_id, task_id) in &given {
        if let Some(task_id) = task_id {
            step_of.entry(task_id).or_insert(step_id);
        }
    }
    // The tasks to bring to each progress, written together.
    let mut late: Vec<(TaskStatus, Vec<String>)> = Vec::new();
    for (task_id, status) in tasks {
        let Some(step_id) = step_of.get(task_id.as_str()) else {
            continue;
        };
        let progress = progress_in(&steps, step_id);
        if progress == status {
            continue;
        }
        match late.iter_mut().find(|(known, _)| *known == progress) {
            Some((_, task_ids)) => task_ids.push(task_id),
            None => late.push((progress, vec![task_id])),
        }
    }
    let mut finished = Vec::new();
    for (progress, task_ids) in late {
        if progress == TaskStatus::Completed {
            finished.clone_from(&task_ids);
        }
        task::Entity::update_many()
            .set(task::ActiveModel {
                status: Set(progress),
                updated_at: Set(now()),
                ..Default::default()
            })
            .filter(task::Column::Id.is_in(task_ids))
            .exec(db)
            .await?;
    }
    Ok(finished)
}

/// After a task was changed from the planning, brings its card up to date, and
/// to another step when the progress no longer matches the one it is in.
pub async fn follow_task<C: ConnectionTrait>(db: &C, task: &task::Model) -> Result<(), DbErr> {
    let Some((card_id, list_id, column_id)) = search!(card::Entity =>
        StaffTaskId eq task.id.as_str())
    .into_select()
    .select_only()
    .columns([
        card::Column::Id,
        card::Column::ListId,
        card::Column::ColumnId,
    ])
    .into_tuple::<(String, String, String)>()
    .one(db)
    .await?
    else {
        return Ok(());
    };
    let mut changed = card::ActiveModel {
        id: Unchanged(card_id),
        title: Set(task.title.clone()),
        description: Set(task.description.clone()),
        priority: Set(Some(task.priority.db_value().to_string())),
        due_date: Set(task.due_date),
        ..Default::default()
    };
    let steps = steps_of(db, &list_id).await?;
    if progress_in(&steps, &column_id) != task.status {
        let step = step_for(&steps, &task.status).filter(|step| *step != column_id);
        if let Some(step) = step {
            let last = search!(card::Entity => ColumnId eq step, desc Position)
                .into_select()
                .select_only()
                .column(card::Column::Position)
                .into_tuple::<i32>()
                .one(db)
                .await?;
            changed.column_id = Set(step.to_string());
            changed.position = Set(last.map_or(0, |last| last + 1));
        }
    }
    changed.update(db).await?;
    Ok(())
}

pub async fn set_progress<C: ConnectionTrait>(
    db: &C,
    task_id: &str,
    progress: TaskStatus,
) -> Result<(), DbErr> {
    task::ActiveModel {
        id: Unchanged(task_id.to_string()),
        status: Set(progress),
        ..Default::default()
    }
    .update(db)
    .await?;
    Ok(())
}

/// A task just made, and the account it is given in the name of.
pub struct GivenTask {
    pub task_id: String,
    actor_id: String,
}

/// Makes the task that gives `card` to `assignee`; `tell_assignee` comes once it is
/// kept. `data_id` is the server whose data the member's server uses.
pub async fn give<C: ConnectionTrait>(
    db: &C,
    member: &InGuild,
    data_id: &str,
    card: &card::Model,
    assignee: &staff_member::Model,
) -> Result<GivenTask, DbErr> {
    let giver = &member.session.user_id;
    // An administrator outside the staff may give a card: the task is then
    // made in the name of who gets it.
    let creator = search!(staff_member::Entity =>
            GuildId eq assignee.guild_id.as_str(), UserId eq giver.as_str())
    .into_select()
    .select_only()
    .columns([staff_member::Column::Id, staff_member::Column::UserId])
    .into_tuple::<(String, String)>()
    .one(db)
    .await?;
    let (creator_id, actor_id) =
        creator.unwrap_or_else(|| (assignee.id.clone(), assignee.user_id.clone()));
    let task = task::ActiveModel {
        guild_id: Set(data_id.to_string()),
        title: Set(card.title.clone()),
        description: Set(card.description.clone()),
        priority: Set(priority_of(card)),
        due_date: Set(card.due_date),
        assignee_id: Set(assignee.id.clone()),
        creator_id: Set(creator_id),
        status: Set(TaskStatus::Pending),
        ..Default::default()
    }
    .insert(db)
    .await?;

    Ok(GivenTask {
        task_id: task.id,
        actor_id,
    })
}

/// Tells `assignee` about the task they were given, unless they gave it to themselves.
pub async fn tell_assignee(
    db: &ADb,
    member: &InGuild,
    card: &card::Model,
    assignee: &staff_member::Model,
    given: &GivenTask,
) {
    let task = ToldTask {
        id: &given.task_id,
        title: &card.title,
        priority: priority_of(card),
        actor_id: &given.actor_id,
    };
    tell_of_task(db, member, &assignee.user_id, task).await;
}

/// What the one in charge hears about a task.
pub struct ToldTask<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub priority: TaskPriority,
    /// The account it is given in the name of.
    pub actor_id: &'a str,
}

/// Tells the account `user_id` about a task `member` gave them, unless it is themselves.
pub async fn tell_of_task(db: &ADb, member: &InGuild, user_id: &str, task: ToldTask<'_>) {
    if user_id == member.session.user_id {
        return;
    }
    let guild_id = member.guild_id.as_str();
    let lang = language::spoken_on(db, guild_id).await;
    let message = lang
        .get("bot.y6_staff_task_message")
        .replace("{priority}", task.priority.db_value())
        .replace("{title}", task.title);
    let title = lang.get("bot.y6_staff_task_title");
    let notice = Notice {
        guild_id,
        user_id,
        kind: &sending::TASK_ASSIGNED,
        title: &title,
        message: &message,
        severity: Severity::Info,
        link: Some("/planning"),
        actor_id: Some(task.actor_id),
        data: Some(json!({ "taskId": task.id })),
    };
    // The task is made: a notification that can't be written doesn't undo it.
    sending::send_or_log(db, notice, sending::Ways::default()).await;
}
