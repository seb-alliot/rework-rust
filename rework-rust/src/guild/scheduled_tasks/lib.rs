//! `/api/dashboard/guilds/{guild_id}/schedules`: what the server asked the
//! bot to do at set times: empty a channel, export data, back up the server,
//! post a message, run a giveaway, close or open a channel, boost the XP.
//!
//! Writing and running a task stay with the bot: it holds the timers.
pub mod formulaires;
mod routes;

pub use routes::routes;
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::{prelude::*, translation::t};

use base_discord::server_content::server;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_automations::scheduled_task as task;
use guild_core::{access::InGuild, features::sections};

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
    let tasks = task::Entity::find()
        .filter(task::Column::GuildId.eq(member.guild_id.as_str()))
        .order_by_desc(task::Column::CreatedAt)
        .all(db);
    let (server, tasks) = tokio::join!(server::server(&member.guild_id), tasks);
    if server?.is_none() {
        let why = t("api.server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let tasks = tasks?;
    let tasks: Vec<_> = tasks.iter().map(task_as_json).collect();
    Ok(Json(tasks).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownTask<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub name: &'a str,
    #[serde(rename = "type")]
    pub kind: &'a str,
    pub cron: &'a str,
    pub enabled: bool,
    pub target_id: Option<&'a str>,
    pub last_run: Option<String>,
    pub message: Option<&'a str>,
    pub message_embed: Option<&'a Value>,
    pub allow_mentions: bool,
    pub run_once: bool,
    pub giveaway_template_id: Option<&'a str>,
    pub xp_boost_multiplier: Option<f64>,
    pub xp_boost_hours: Option<i32>,
    pub created_at: String,
    pub updated_at: String,
}

fn task_as_json(task: &task::Model) -> ShownTask<'_> {
    ShownTask {
        id: &task.id,
        guild_id: &task.guild_id,
        name: &task.name,
        kind: &task.kind,
        cron: &task.cron,
        enabled: task.enabled,
        target_id: task.target_id.as_deref(),
        last_run: task.last_run.as_ref().map(iso_date),
        message: task.message.as_deref(),
        message_embed: task.message_embed.as_ref(),
        allow_mentions: task.allow_mentions,
        run_once: task.run_once,
        giveaway_template_id: task.giveaway_template_id.as_deref(),
        xp_boost_multiplier: task.xp_boost_multiplier,
        xp_boost_hours: task.xp_boost_hours,
        created_at: iso_date(&task.created_at),
        updated_at: iso_date(&task.updated_at),
    }
}
