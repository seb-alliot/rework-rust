//! `/api/dashboard/guilds/{guild_id}/schedules`: what the server asked the
//! bot to do at set times: empty a channel, export data, back up the server,
//! post a message.
//!
//! Writing and running a task stay with the bot: it holds the timers.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use crate::{
    common::{format::iso_date, response::Failure},
    discord::server,
    entities::scheduled_task as task,
    guild::{access::InGuild, features::sections},
};

/// `GET /schedules`: the tasks of the server, the latest first, for its
/// administrators.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    if !member.access.can_manage_settings() {
        return Err(sections::admins_only());
    }
    if server::server(&member.guild_id).await?.is_none() {
        let why = t("api.server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let tasks = task::Entity::find()
        .filter(task::Column::GuildId.eq(member.guild_id.as_str()))
        .order_by_desc(task::Column::CreatedAt)
        .all(db)
        .await?;
    let tasks: Vec<Value> = tasks.iter().map(shown).collect();
    Ok(Json(tasks).into_response())
}

fn shown(task: &task::Model) -> Value {
    json!({
        "id": task.id,
        "guildId": task.guild_id,
        "name": task.name,
        "type": task.kind,
        "cron": task.cron,
        "enabled": task.enabled,
        "targetId": task.target_id,
        "lastRun": task.last_run.as_ref().map(iso_date),
        "message": task.message,
        "messageEmbed": task.message_embed,
        "allowMentions": task.allow_mentions,
        "runOnce": task.run_once,
        "createdAt": iso_date(&task.created_at),
        "updatedAt": iso_date(&task.updated_at),
    })
}
