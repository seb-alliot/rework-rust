//! `/api/dashboard/guilds/{guild_id}/tasks`: what the staff was given to do.
//!
//! Giving, changing and removing a task stay with the bot: it tells the one
//! in charge on Discord.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::{
    common::response::Failure,
    entities::staff_task as task,
    guild::{
        absences::{rows, staff_by_id},
        access::InGuild,
        network::data_server,
    },
};

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Asked {
    /// Only the tasks of this member of the staff.
    assignee_id: String,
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
    let mut tasks = task::Entity::find()
        .filter(task::Column::GuildId.eq(data_id))
        .order_by_asc(task::Column::DueDate);
    if !asked.assignee_id.is_empty() {
        tasks = tasks.filter(task::Column::AssigneeId.eq(asked.assignee_id.as_str()));
    }
    let tasks = tasks.all(db).await?;
    let people = tasks
        .iter()
        .flat_map(|task| [task.assignee_id.as_str(), task.creator_id.as_str()]);
    let staff = staff_by_id(db, people).await?;

    let tasks: Vec<Value> = tasks
        .iter()
        .map(|task| {
            let mut shown = rows::task(task);
            shown["assignee"] = staff.get(&task.assignee_id).map(rows::staff_member).into();
            shown["creator"] = staff.get(&task.creator_id).map(rows::staff_member).into();
            shown
        })
        .collect();
    Ok(Json(json!({ "tasks": tasks })).into_response())
}
