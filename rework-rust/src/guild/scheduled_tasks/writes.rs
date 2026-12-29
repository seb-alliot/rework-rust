//! The tasks written, removed and run. The bot holds the timers: it is told of each
//! write.
use runique::sea_orm::{ActiveValue::Unchanged, TransactionTrait};
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use super::{
    formulaires::KINDS,
    sent_task::{Aim, embed_in, message_in},
    task, task_as_json, timer_cron,
};
use base_bot::told::after_write::{SCHEDULE, SCHEDULE_RUN, tell_bot_about};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::set_if_present;
use base_discord::server_content::server;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::is_truthy;
use guild_core::{access::InGuild, features::sections, free_plan, hold_server, journal};

/// How many tasks the free plan allows, and how the bot names them.
const FREE_LIMIT: (&str, u64) = ("bot.x10_freequota_label_scheduled_tasks", 2);

#[derive(Deserialize)]
pub struct TaskInPath {
    schedule_id: String,
}

pub(super) fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

/// `POST /schedules`
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let task = create(&engine, &member, &body).await?;
    Ok(Json(task_as_json(&task)).into_response())
}

/// `PATCH /schedules/{schedule_id}`: only what is sent changes.
pub async fn change_sent(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(TaskInPath { schedule_id }): Path<TaskInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let task = change(&engine, &member, &schedule_id, &body).await?;
    Ok(Json(task_as_json(&task)).into_response())
}

/// `DELETE /schedules/{schedule_id}`
pub async fn remove_sent(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(TaskInPath { schedule_id }): Path<TaskInPath>,
) -> Result<Response, Failure> {
    remove(&engine, &member, &schedule_id).await?;
    Ok(Json(json!({ "success": true })).into_response())
}

/// `POST /schedules/{schedule_id}/run`
pub async fn run_sent(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(TaskInPath { schedule_id }): Path<TaskInPath>,
) -> Result<Response, Failure> {
    run(&engine, &member, &schedule_id).await?;
    Ok(Json(json!({ "success": true })).into_response())
}

/// The administrators only, on a server the bot is in.
async fn enter(member: &InGuild) -> Result<(), Failure> {
    if !member.access.can_manage_settings() {
        return Err(sections::admins_only());
    }
    if server::server(&member.guild_id).await?.is_none() {
        let why = t("api.server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    Ok(())
}

async fn task_of(db: &ADb, guild_id: &str, id: &str) -> Result<task::Model, Failure> {
    let found = search!(task::Entity => Id eq id, GuildId eq guild_id)
        .first(db)
        .await?;
    found.ok_or_else(|| {
        let why = t("api.scheduled_task_not_found");
        Failure::refused(StatusCode::NOT_FOUND, &why)
    })
}

fn is_kind(kind: &str) -> bool {
    KINDS.iter().any(|(known, ..)| *known == kind)
}

/// A text sent and not empty.
fn filled<'a>(body: &'a Value, name: &str) -> Option<&'a str> {
    body[name].as_str().filter(|text| !text.is_empty())
}

pub async fn create(
    engine: &AEngine,
    member: &InGuild,
    body: &Value,
) -> Result<task::Model, Failure> {
    enter(member).await?;
    if !is_truthy(body) {
        return Err(refused("api.scheduled_task_unreadable"));
    }
    let needed = (
        filled(body, "name"),
        filled(body, "type"),
        filled(body, "cron"),
    );
    let (Some(name), Some(kind), Some(cron)) = needed else {
        return Err(refused("api.scheduled_task_incomplete"));
    };
    if !is_kind(kind) {
        return Err(refused("api.scheduled_task_kind_unknown"));
    }
    if !timer_cron::is_valid(cron) {
        return Err(refused("api.scheduled_task_cron_invalid"));
    }
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let aim = Aim::of(kind, body, None);
    aim.check(db, guild_id, kind).await?;

    let row = task::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        name: Set(name.to_string()),
        kind: Set(kind.to_string()),
        cron: Set(cron.to_string()),
        target_id: Set(aim.target_id),
        enabled: Set(body["enabled"].as_bool().unwrap_or(true)),
        message: Set(message_in(&body["message"])),
        message_embed: Set(embed_in(&body["messageEmbed"])),
        allow_mentions: Set(body["allowMentions"] == true),
        run_once: Set(body["runOnce"] == true),
        giveaway_template_id: Set(aim.template_id),
        xp_boost_multiplier: Set(aim.multiplier),
        xp_boost_hours: Set(aim.hours),
        ..Default::default()
    };
    let is_free = free_plan::is_on(db, guild_id).await?;
    let transaction = db.begin().await?;
    if is_free {
        // Held meanwhile: two requests at once could pass the limit.
        hold_server(&transaction, guild_id).await?;
        let kept = search!(task::Entity => GuildId eq guild_id).into_select();
        if kept.count(&transaction).await? >= FREE_LIMIT.1 {
            return Err(free_plan::over_limit(db, guild_id, FREE_LIMIT).await);
        }
    }
    let task = row.insert(&transaction).await?;
    transaction.commit().await?;

    written(
        engine,
        member,
        "Création planification",
        &task,
        &described(&task),
    )
    .await;
    if task.enabled {
        tell_bot_about(guild_id, SCHEDULE, json!({ "scheduleId": task.id }));
    }
    Ok(task)
}

pub async fn change(
    engine: &AEngine,
    member: &InGuild,
    id: &str,
    body: &Value,
) -> Result<task::Model, Failure> {
    enter(member).await?;
    if !is_truthy(body) {
        return Err(refused("api.scheduled_task_unreadable"));
    }
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let before = task_of(db, guild_id, id).await?;
    let kind = filled(body, "type").unwrap_or(&before.kind);
    if !is_kind(kind) {
        return Err(refused("api.scheduled_task_kind_unknown"));
    }
    if filled(body, "cron").is_some_and(|cron| !timer_cron::is_valid(cron)) {
        return Err(refused("api.scheduled_task_cron_invalid"));
    }
    // Judged as the task will be. One turned off may stay incomplete: a broken task can
    // be stopped, and is judged when it is turned on again.
    let aim = Aim::of(kind, body, Some(&before));
    if body["enabled"].as_bool().unwrap_or(before.enabled) {
        aim.check(db, guild_id, kind).await?;
    }

    let sent = |name: &str| filled(body, name).map(str::to_string);
    let is_on = |name: &str| set_if_present(body.get(name).map(|sent| *sent == true));
    let changes = task::ActiveModel {
        id: Unchanged(before.id.clone()),
        name: set_if_present(sent("name")),
        kind: set_if_present(sent("type")),
        cron: set_if_present(sent("cron")),
        target_id: Set(aim.target_id),
        enabled: set_if_present(body["enabled"].as_bool()),
        message: set_if_present(body.get("message").map(message_in)),
        message_embed: set_if_present(body.get("messageEmbed").map(embed_in)),
        allow_mentions: is_on("allowMentions"),
        run_once: is_on("runOnce"),
        giveaway_template_id: Set(aim.template_id),
        xp_boost_multiplier: Set(aim.multiplier),
        xp_boost_hours: Set(aim.hours),
        ..Default::default()
    };
    let task = changes.update(db).await?;

    let action = "Modification planification";
    written(engine, member, action, &task, &described(&task)).await;
    tell_bot_about(guild_id, SCHEDULE, json!({ "scheduleId": task.id }));
    Ok(task)
}

pub async fn remove(engine: &AEngine, member: &InGuild, id: &str) -> Result<(), Failure> {
    enter(member).await?;
    let db = &engine.db;
    let task = task_of(db, &member.guild_id, id).await?;
    task::Entity::delete_by_id(task.id.clone()).exec(db).await?;
    // Without its line, the bot stops the timer.
    let about = json!({ "scheduleId": task.id });
    tell_bot_about(&member.guild_id, SCHEDULE, about);
    let details = format!(
        "Nom: {} | Type: {} | Cron: {}",
        task.name, task.kind, task.cron
    );
    written(engine, member, "Suppression planification", &task, &details).await;
    Ok(())
}

/// Has the bot do the task now, without waiting for the end of it.
pub async fn run(engine: &AEngine, member: &InGuild, id: &str) -> Result<(), Failure> {
    enter(member).await?;
    let task = task_of(&engine.db, &member.guild_id, id).await?;
    let about = json!({ "scheduleId": task.id });
    tell_bot_about(&member.guild_id, SCHEDULE_RUN, about);
    let details = format!(
        "Nom: {} | Type: {} | Exécution manuelle déclenchée par le staff",
        task.name, task.kind
    );
    written(engine, member, "Exécution planification", &task, &details).await;
    Ok(())
}

fn described(task: &task::Model) -> String {
    let target = task.target_id.as_deref();
    let target = target.map(|id| format!(" | Cible: {id}"));
    format!(
        "Nom: {} | Type: {} | Cron: {}{} | Actif: {}",
        task.name,
        task.kind,
        task.cron,
        target.unwrap_or_default(),
        task.enabled
    )
}

async fn written(
    engine: &AEngine,
    member: &InGuild,
    action: &str,
    task: &task::Model,
    details: &str,
) {
    forget_server_at_once(engine, &member.guild_id).await;
    let entry = journal::Entry {
        module: "Planificateur",
        action,
        details,
        kind: "Settings",
        channel_id: None,
    };
    journal::note_about(&engine.db, member, entry, task.name.clone()).await;
}
