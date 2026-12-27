//! `/api/dashboard/guilds/{guild_id}/auto-thread`: the configurations that
//! open a thread under the messages of a channel, tried in their order.
//!
//! Creating and changing a configuration stay with the bot: it checks the
//! channel on Discord and the conditions with the code the dashboard shares.
//! The rules that name the threads are changed here, one at a time; the bot writes
//! the journal once the configuration is saved with them.
mod configurations;
pub mod naming_rules;

pub use guild_core::access::Doing;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use sea_orm::{QueryTrait, TransactionTrait};

use super::thread_rows;
use base_database::{db::now, places::numbered};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::cut_text;
use configurations::{
    MOST_IN_CHANNEL, ShownConfig, all_configurations, changed, find_configuration, not_found,
    of_channel,
};
use entities_channels::auto_thread_config::{ActiveModel, Column, Entity, Model};
use entities_servers::guild;
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    hold_server, journal,
};

/// The module, and its section.
const AUTO_THREAD: &str = "auto_thread";

const JOURNAL: &str = "Auto-Thread";

const LONGEST_NAME: usize = 80;

/// Refuses a server where the module is off, and a member its section doesn't
/// let do this. The module covers everything the channels page manages.
pub async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<(), Failure> {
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
    let configs = all_configurations(db, &member.guild_id).await?;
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
    let transaction = db.begin().await?;
    hold_server(&transaction, guild_id).await?;
    let known: Vec<String> = of_channel(guild_id, channel_id)
        .select_only()
        .column(Column::Id)
        .into_tuple()
        .all(&transaction)
        .await?;
    // Each configuration of the channel once: a partial order, or one naming a
    // configuration twice, would leave two at the same place.
    let is_whole =
        ordered.len() == known.len() && known.iter().all(|id| ordered.contains(&id.as_str()));
    if !is_whole {
        let why = t("api.auto_thread_order_incomplete");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }

    let places: Vec<(&str, i32)> = ordered.into_iter().zip(0..).collect();
    numbered::<Entity>(
        Column::Id,
        Column::Position,
        Some(Column::UpdatedAt),
        &places,
    )
    .exec(&transaction)
    .await?;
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
    let configs = all_configurations(db, guild_id).await?;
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
    let transaction = db.begin().await?;
    hold_server(&transaction, guild_id).await?;
    let original = find_configuration(&transaction, guild_id, &id).await?;
    let channel = Entity::find()
        .select_only()
        .column(Column::ChannelId)
        .filter(Column::Id.eq(id.as_str()))
        .filter(Column::GuildId.eq(guild_id))
        .into_query();
    let places = Entity::find()
        .select_only()
        .column(Column::Position)
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::ChannelId.in_subquery(channel))
        .into_tuple::<i32>()
        .all(&transaction)
        .await?;
    if places.len() >= MOST_IN_CHANNEL {
        let why = t("api.auto_thread_channel_full");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let last = places.into_iter().max();
    let name = format!("{} (copie)", original.name);

    let copy = ActiveModel {
        guild_id: Set(original.guild_id),
        channel_id: Set(original.channel_id.clone()),
        name: Set(cut_text(&name, LONGEST_NAME).to_string()),
        enabled: Set(false),
        position: Set(last.map_or(0, |last| last + 1)),
        trigger: Set(original.trigger),
        conditions: Set(original.conditions),
        naming_mode: Set(original.naming_mode),
        naming_rules: Set(original.naming_rules),
        archive_minutes: Set(original.archive_minutes),
        rename_permission: Set(original.rename_permission),
        allow_bots: Set(original.allow_bots),
        thread_count: Set(0),
        reject_action: Set(original.reject_action),
        reject_delay_seconds: Set(original.reject_delay_seconds),
        reject_message: Set(original.reject_message),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;

    changed(&engine, guild_id).await;
    let entry = journal::Entry {
        module: JOURNAL,
        action: "Duplication d’une configuration Auto-Thread",
        details: &format!("« {} » copiée.", original.name),
        kind: "Manuel",
        channel_id: Some(&original.channel_id),
    };
    journal::note(db, &member, entry).await;
    Ok(Json(json!({ "ok": true, "config": ShownConfig::from(copy) })).into_response())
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
    let removed = Entity::delete_many()
        .filter(Column::Id.eq(id))
        .filter(Column::GuildId.eq(guild_id))
        .exec_with_returning(db)
        .await?;
    let removed = removed.into_iter().next().ok_or_else(not_found)?;
    thread_rows::settle_parent(&engine, guild_id, &removed.id).await;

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
pub async fn turn_in_channel(
    engine: &AEngine,
    guild_id: &str,
    channel_id: &str,
    is_on: bool,
) -> Result<(), DbErr> {
    let transaction = engine.db.begin().await?;
    hold_server(&transaction, guild_id).await?;
    let turned = Entity::update_many()
        .col_expr(Column::Enabled, Expr::value(is_on))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::ChannelId.eq(channel_id))
        .exec(&transaction)
        .await?;
    if is_on && turned.rows_affected == 0 {
        ActiveModel {
            guild_id: Set(guild_id.to_string()),
            channel_id: Set(channel_id.to_string()),
            naming_mode: Set("first_line".to_string()),
            ..Default::default()
        }
        .insert(&transaction)
        .await?;
    }
    transaction.commit().await?;
    changed(engine, guild_id).await;
    Ok(())
}
