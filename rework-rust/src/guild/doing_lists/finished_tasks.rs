//! Tells the automations that a task of the planning is finished, whatever finished it: the
//! planning itself, or its card in a list.
use runique::{aliases::ADb, prelude::*};

use base_bot::told::business_events::{BusinessEvent, announce};
use entities_team::{staff_task as task, staff_task::TaskStatus};
use guild_core::staff_rows::staff_by_id;

/// Whether the task was finished already, read before writing on it.
pub async fn is_finished<C: ConnectionTrait>(db: &C, task_id: &str) -> Result<bool, DbErr> {
    let finished = search!(task::Entity => Id eq task_id, Status eq TaskStatus::Completed)
        .into_select()
        .count(db)
        .await?;
    Ok(finished > 0)
}

/// Announces those of `task_ids` that are finished. Only for tasks that weren't before the
/// write, and once it is committed: told again, a task would start the automations again.
pub async fn tell_finished(db: &ADb, task_ids: &[String]) {
    if task_ids.is_empty() {
        return;
    }
    // The write is done: what can't be told doesn't undo it.
    if let Err(error) = try_telling(db, task_ids).await {
        tracing::warn!(%error, "tâches terminées non annoncées");
    }
}

async fn try_telling(db: &ADb, task_ids: &[String]) -> Result<(), DbErr> {
    let ids: Vec<&str> = task_ids.iter().map(String::as_str).collect();
    let finished = search!(task::Entity => Id in (ids), Status eq TaskStatus::Completed)
        .all(db)
        .await?;
    let staff = staff_by_id(db, finished.iter().map(|task| task.assignee_id.as_str())).await?;
    for task in finished {
        let Some(assignee) = staff.get(&task.assignee_id) else {
            continue;
        };
        let told = BusinessEvent::StaffTaskCompleted {
            task_id: task.id,
            user_id: assignee.user_id.clone(),
            title: task.title,
            priority: task.priority.db_value().to_string(),
        };
        announce(&task.guild_id, &told);
    }
    Ok(())
}
