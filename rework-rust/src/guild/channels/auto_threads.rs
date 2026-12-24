//! `/api/dashboard/guilds/{guild_id}/auto-thread`: the configurations that
//! open a thread under the messages of a channel, tried in their order.
//!
//! Creating and changing a configuration stay with the bot: it checks the
//! channel on Discord and the conditions with the code the dashboard shares.
//! The rules that name the threads are changed here, one at a time; the bot writes
//! the journal once the configuration is saved with them.
pub mod naming_rules;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::TransactionTrait;

use crate::guild::{
    access::{InGuild, Own},
    channels::thread_rows,
    features::sections::{self, Sections},
    journal, save,
};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{db::now, format::iso_date, request::JsonBody, response::Failure, sent_values::cut},
    entities::{
        auto_thread_config::{ActiveModel, Column, Entity, Model},
        guild,
    },
};

/// The module, and its section.
const AUTO_THREAD: &str = "auto_thread";
const JOURNAL: &str = "Auto-Thread";

/// Past this, nobody can tell in which order they are tried.
const MOST_IN_CHANNEL: usize = 10;
const LONGEST_NAME: usize = 80;

pub(crate) enum Doing {
    Reading,
    Writing,
    Removing,
}

/// Refuses a server where the module is off, and a member its section doesn't
/// let do this. The module covers everything the channels page manages.
pub(crate) async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<(), Failure> {
    let rights = Sections::of(db, member, AUTO_THREAD)
        .await?
        .rights(AUTO_THREAD);
    if member.access.can_manage_settings() {
        return Ok(());
    }
    let (is_allowed, refusal) = match doing {
        Doing::Reading => (rights.can_view, sections::closed(AUTO_THREAD)),
        Doing::Writing => (rights.can_configure, sections::admins_only()),
        Doing::Removing => (rights.can_delete, sections::admins_only()),
    };
    if is_allowed { Ok(()) } else { Err(refusal) }
}

#[derive(Deserialize)]
pub struct ConfigInPath {
    id: String,
}

/// `GET /auto-thread`: whether threads open by themselves, and under which
/// channels.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let server: Option<(bool, Option<Vec<String>>, bool)> =
        guild::Entity::find_by_id(member.guild_id.as_str())
            .select_only()
            .columns([
                guild::Column::AutoThreadEnabled,
                guild::Column::AutoThreadChannels,
                guild::Column::AutoThreadBotsEnabled,
            ])
            .into_tuple()
            .one(db)
            .await?;
    let Some((enabled, channels, bots_enabled)) = server else {
        let why = t("api.guild_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    Ok(Json(json!({
        "enabled": enabled,
        "channels": channels.unwrap_or_default(),
        "botsEnabled": bots_enabled,
    }))
    .into_response())
}

/// `GET /auto-thread/configs`: by channel, then in the order they are tried.
pub async fn read_configs(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let configs = all(db, &member.guild_id).await?;
    Ok(Json(json!({ "configs": configs })).into_response())
}

/// `POST /auto-thread/configs/reorder`: `{ channelId, ids }`, every
/// configuration of the channel in its new order.
pub async fn reorder(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let guild_id = member.guild_id.as_str();

    let channel_id = body.get("channelId").and_then(Value::as_str);
    let channel_id = channel_id.unwrap_or_default();
    let sent = body.get("ids").and_then(Value::as_array);
    let ordered: Vec<&str> = sent
        .map(|ids| ids.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let known: Vec<String> = of_channel(guild_id, channel_id)
        .select_only()
        .column(Column::Id)
        .into_tuple()
        .all(db)
        .await?;
    // Each configuration of the channel once: a partial order, or one naming a
    // configuration twice, would leave two at the same place.
    let is_whole =
        ordered.len() == known.len() && known.iter().all(|id| ordered.contains(&id.as_str()));
    if !is_whole {
        let why = t("api.auto_thread_order_incomplete");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }

    let at = now();
    let transaction = db.begin().await?;
    for (position, id) in ordered.iter().enumerate() {
        Entity::update_many()
            .col_expr(Column::Position, Expr::value(position as i32))
            .col_expr(Column::UpdatedAt, Expr::value(at))
            .filter(Column::Id.eq(*id))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;

    changed(&engine, guild_id).await;
    let entry = journal::Entry {
        module: JOURNAL,
        action: "Ordre des configurations Auto-Thread",
        details: &format!("Nouvel ordre d’évaluation sur le salon {channel_id}."),
        kind: "Manuel",
        channel_id: Some(channel_id),
    };
    journal::note(db, &member, entry).await;
    let configs = all(db, guild_id).await?;
    Ok(Json(json!({ "ok": true, "configs": configs })).into_response())
}

/// `POST /auto-thread/configs/{id}/duplicate`: a copy at the end of the same
/// channel. It starts off: on, it would repeat what the original does.
pub async fn duplicate(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ConfigInPath { id }): Path<ConfigInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let guild_id = member.guild_id.as_str();
    let original = one(db, guild_id, &id).await?;

    let places: Vec<i32> = of_channel(guild_id, &original.channel_id)
        .select_only()
        .column(Column::Position)
        .into_tuple()
        .all(db)
        .await?;
    if places.len() >= MOST_IN_CHANNEL {
        let why = t("api.auto_thread_channel_full");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let last = places.into_iter().max();
    let name = format!("{} (copie)", original.name);

    let copy = ActiveModel {
        guild_id: Set(original.guild_id.clone()),
        channel_id: Set(original.channel_id.clone()),
        name: Set(cut(&name, LONGEST_NAME).to_string()),
        enabled: Set(false),
        position: Set(last.map_or(0, |last| last + 1)),
        trigger: Set(original.trigger.clone()),
        conditions: Set(original.conditions.clone()),
        naming_mode: Set(original.naming_mode.clone()),
        naming_rules: Set(original.naming_rules.clone()),
        archive_minutes: Set(original.archive_minutes),
        rename_permission: Set(original.rename_permission.clone()),
        allow_bots: Set(original.allow_bots),
        thread_count: Set(0),
        reject_action: Set(original.reject_action.clone()),
        reject_delay_seconds: Set(original.reject_delay_seconds),
        reject_message: Set(original.reject_message.clone()),
        ..Default::default()
    }
    .insert(db)
    .await?;

    changed(&engine, guild_id).await;
    let entry = journal::Entry {
        module: JOURNAL,
        action: "Duplication d’une configuration Auto-Thread",
        details: &format!("« {} » copiée.", original.name),
        kind: "Manuel",
        channel_id: Some(&original.channel_id),
    };
    journal::note(db, &member, entry).await;
    Ok(Json(json!({ "ok": true, "config": shown(&copy) })).into_response())
}

/// `DELETE /auto-thread/configs/{id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ConfigInPath { id }): Path<ConfigInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Removing).await?;
    let guild_id = member.guild_id.as_str();
    let removed = one(db, guild_id, &id).await?;

    Entity::delete_many()
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;
    thread_rows::settle(&engine, guild_id, &removed.id).await;

    changed(&engine, guild_id).await;
    let entry = journal::Entry {
        module: JOURNAL,
        action: "Suppression d’une configuration Auto-Thread",
        details: &format!("« {} » supprimée.", removed.name),
        kind: "Manuel",
        channel_id: Some(&removed.channel_id),
    };
    journal::note(db, &member, entry).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// Turns the configurations of a channel on or off, from the view by channel. One
/// that has none is given the usual one.
pub(crate) async fn turn_in_channel(
    engine: &AEngine,
    guild_id: &str,
    channel_id: &str,
    is_on: bool,
) -> Result<(), DbErr> {
    let db = &engine.db;
    if is_on && of_channel(guild_id, channel_id).count(db).await? == 0 {
        ActiveModel {
            guild_id: Set(guild_id.to_string()),
            channel_id: Set(channel_id.to_string()),
            naming_mode: Set("first_line".to_string()),
            ..Default::default()
        }
        .insert(db)
        .await?;
    } else {
        Entity::update_many()
            .col_expr(Column::Enabled, Expr::value(is_on))
            .col_expr(Column::UpdatedAt, Expr::value(now()))
            .filter(Column::GuildId.eq(guild_id))
            .filter(Column::ChannelId.eq(channel_id))
            .exec(db)
            .await?;
    }
    changed(engine, guild_id).await;
    Ok(())
}

/// To call after any write. The server keeps the list of the channels where a
/// configuration is on, which the view by channel reads: it is rebuilt, and the
/// bot reads the configurations again.
async fn changed(engine: &AEngine, guild_id: &str) {
    let db = &engine.db;
    let channels: Result<Vec<String>, DbErr> = Entity::find()
        .select_only()
        .column(Column::ChannelId)
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::Enabled.eq(true))
        .distinct()
        .order_by_asc(Column::ChannelId)
        .into_tuple()
        .all(db)
        .await;
    let mirrored = match channels {
        Ok(channels) => {
            let changes = guild::ActiveModel {
                auto_thread_channels: Set(Some(channels)),
                ..Default::default()
            };
            save(db, guild_id, changes).await.map(|_| ())
        }
        Err(error) => Err(error),
    };
    if let Err(error) = mirrored {
        tracing::warn!(%error, guild_id, "salons en auto-thread non recopiés sur le serveur");
    }
    forget_server_at_once(engine, guild_id).await;
}

/// Each server of a network keeps its own configurations.
fn of_channel(guild_id: &str, channel_id: &str) -> Select<Entity> {
    Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::ChannelId.eq(channel_id))
}

/// The configuration `id` of the server; refused when it has none.
async fn one(db: &ADb, guild_id: &str, id: &str) -> Result<Model, Failure> {
    let found = Entity::find()
        .filter(Column::Id.eq(id))
        .filter(Column::GuildId.eq(guild_id))
        .one(db)
        .await?;
    found.ok_or_else(|| {
        Failure::refused(
            StatusCode::NOT_FOUND,
            &t("api.auto_thread_config_not_found"),
        )
    })
}

async fn all(db: &ADb, guild_id: &str) -> Result<Vec<Value>, DbErr> {
    let configs = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .order_by_asc(Column::ChannelId)
        .order_by_asc(Column::Position)
        .order_by_asc(Column::CreatedAt)
        .all(db)
        .await?;
    Ok(configs.iter().map(shown).collect())
}

fn shown(config: &Model) -> Value {
    json!({
        "id": config.id,
        "guildId": config.guild_id,
        "channelId": config.channel_id,
        "name": config.name,
        "enabled": config.enabled,
        "position": config.position,
        "trigger": config.trigger,
        "conditions": config.conditions,
        "namingMode": config.naming_mode,
        "namingRules": config.naming_rules,
        "archiveMinutes": config.archive_minutes,
        "renamePermission": config.rename_permission,
        "allowBots": config.allow_bots,
        "threadCount": config.thread_count,
        "rejectAction": config.reject_action,
        "rejectDelaySeconds": config.reject_delay_seconds,
        "rejectMessage": config.reject_message,
        "createdAt": iso_date(&config.created_at),
        "updatedAt": iso_date(&config.updated_at),
    })
}
