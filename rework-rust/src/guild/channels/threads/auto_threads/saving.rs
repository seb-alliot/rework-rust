//! A configuration made or changed whole, and the module turned on for a list of
//! channels.
use std::collections::HashSet;

use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
};

use super::{
    AUTO_THREAD, ActiveModel, Column, ConfigInPath, Doing, Entity, JOURNAL, Model,
    configurations::{MOST_IN_CHANNEL, ShownConfig, changed, find_configuration, of_channel},
    enter,
    sent_configuration::configuration_in,
    turn_in_channel,
};
use crate::threads::thread_rows;
use base_cache::shared_with_bot::forget_server_at_once;
use base_discord::server_content::server::{self, Server, kind};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::is_truthy;
use entities_servers::guild;
use guild_core::{
    access::{InGuild, Own},
    features, hold_server, journal, save,
};

const MOST_IN_SERVER: u64 = 100;

fn takes_threads(server: Option<&Server>, channel_id: &str) -> bool {
    let channel = server.and_then(|server| server.channel(channel_id));
    channel.is_some_and(|channel| matches!(channel.kind, kind::TEXT | kind::ANNOUNCEMENT))
}

async fn check_channel(guild_id: &str, channel_id: &str) -> Result<(), Failure> {
    let server = server::server(guild_id).await?;
    if takes_threads((*server).as_ref(), channel_id) {
        return Ok(());
    }
    let why = t("api.auto_thread_channel_invalid");
    Err(Failure::refused(StatusCode::BAD_REQUEST, &why))
}

/// How many configurations the channel has, and the place that follows theirs.
async fn end_of_channel(
    transaction: &DatabaseTransaction,
    guild_id: &str,
    channel_id: &str,
) -> Result<(usize, i32), DbErr> {
    let places: Vec<i32> = of_channel(guild_id, channel_id)
        .select_only()
        .column(Column::Position)
        .into_tuple()
        .all(transaction)
        .await?;
    let last = places.iter().max().map_or(0, |last| last + 1);
    Ok((places.len(), last))
}

fn answer(config: Model) -> Response {
    Json(json!({ "ok": true, "config": ShownConfig::from(config) })).into_response()
}

/// `POST /auto-thread/configs`
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;
    create(&engine, &member, &body).await.map(answer)
}

/// A new configuration, at the end of those of its channel.
pub async fn create(engine: &AEngine, member: &InGuild, sent: &Value) -> Result<Model, Failure> {
    let guild_id = member.guild_id.as_str();
    let channel_id = sent["channelId"].as_str().unwrap_or_default();
    check_channel(guild_id, channel_id).await?;
    let config = configuration_in(sent)?;

    let transaction = engine.db.begin().await?;
    hold_server(&transaction, guild_id).await?;
    let in_server = search!(Entity => GuildId eq guild_id)
        .into_select()
        .count(&transaction)
        .await?;
    let (in_channel, position) = end_of_channel(&transaction, guild_id, channel_id).await?;
    if in_server >= MOST_IN_SERVER || in_channel >= MOST_IN_CHANNEL {
        let most = [MOST_IN_CHANNEL as u64, MOST_IN_SERVER];
        let why = tf("api.auto_thread_limit", &most);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let config = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        channel_id: Set(channel_id.to_string()),
        position: Set(position),
        ..config
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;

    changed(engine, guild_id).await;
    let entry = journal::Entry {
        module: JOURNAL,
        action: "Création d’une configuration Auto-Thread",
        details: &format!("« {} » sur le salon {channel_id}.", config.name),
        kind: "Manuel",
        channel_id: Some(channel_id),
    };
    journal::note(&engine.db, member, entry).await;
    Ok(config)
}

/// `PUT /auto-thread/configs/{id}`
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ConfigInPath { id }): Path<ConfigInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;
    let _turn = thread_rows::wait_for_turn(&member.guild_id, &id).await;
    let config = replace(&engine, &member, &id, &body).await?;
    thread_rows::settle_parent(&engine, &member.guild_id, &id).await;
    Ok(answer(config))
}

/// Writes the configuration `id` whole. The caller holds its turn
/// (`thread_rows::wait_for_turn`), then settles it.
pub async fn replace(
    engine: &AEngine,
    member: &InGuild,
    id: &str,
    sent: &Value,
) -> Result<Model, Failure> {
    let guild_id = member.guild_id.as_str();
    let saved = find_configuration(&engine.db, guild_id, id).await?;
    let channel_id = sent["channelId"].as_str().unwrap_or(&saved.channel_id);
    if channel_id != saved.channel_id {
        check_channel(guild_id, channel_id).await?;
    }
    let mut config = configuration_in(sent)?;

    let transaction = engine.db.begin().await?;
    hold_server(&transaction, guild_id).await?;
    let saved = find_configuration(&transaction, guild_id, id).await?;
    if channel_id != saved.channel_id {
        // In another channel, it is the last one tried.
        let (in_channel, position) = end_of_channel(&transaction, guild_id, channel_id).await?;
        if in_channel >= MOST_IN_CHANNEL {
            let why = t("api.auto_thread_channel_full");
            return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
        }
        config.channel_id = Set(channel_id.to_string());
        config.position = Set(position);
    }
    config.id = Set(saved.id);
    let config = config.update(&transaction).await?;
    transaction.commit().await?;

    changed(engine, guild_id).await;
    let state = if config.enabled {
        "active"
    } else {
        "désactivée"
    };
    let entry = journal::Entry {
        module: JOURNAL,
        action: "Modification d’une configuration Auto-Thread",
        details: &format!("« {} » ({state}).", config.name),
        kind: "Manuel",
        channel_id: Some(channel_id),
    };
    journal::note(&engine.db, member, entry).await;
    Ok(config)
}

/// `PATCH /auto-thread`, with `{ enabled, channels }`: either one alone, or both.
pub async fn switch(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let guild_id = member.guild_id.as_str();
    if !is_truthy(&body) {
        let why = t("api.settings_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    if let Some(enabled) = body.get("enabled") {
        let is_on = is_truthy(enabled);
        let transaction = db.begin().await?;
        let changes = guild::ActiveModel {
            auto_thread_enabled: Set(is_on),
            ..Default::default()
        };
        save(&transaction, guild_id, changes).await?;
        features::switch(&transaction, guild_id, &[(AUTO_THREAD, is_on)]).await?;
        transaction.commit().await?;
        forget_server_at_once(&engine, guild_id).await;
    }
    let sent = body.get("channels").and_then(Value::as_array);
    if let Some(sent) = sent {
        let wanted = sent.iter().filter_map(Value::as_str).collect();
        open_only_in(&engine, guild_id, wanted).await?;
    }
    let count = sent.map_or(0, Vec::len);
    let details = format!("Configuration Auto-Thread mise à jour (salons: {count}).");
    let action = "Sauvegarde configuration Auto-Thread";
    journal::note_by_hand(db, &member, JOURNAL, action, &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// Turns the configurations on in the channels `wanted`, and off in all others.
async fn open_only_in(
    engine: &AEngine,
    guild_id: &str,
    wanted: HashSet<&str>,
) -> Result<(), Failure> {
    let armed: HashSet<String> = search!(Entity => GuildId eq guild_id, Enabled eq true)
        .into_select()
        .select_only()
        .column(Column::ChannelId)
        .distinct()
        .into_tuple::<String>()
        .all(&engine.db)
        .await?
        .into_iter()
        .collect();
    let server = server::server(guild_id).await?;
    for channel_id in &wanted {
        if !armed.contains(*channel_id) && takes_threads((*server).as_ref(), channel_id) {
            turn_in_channel(engine, guild_id, channel_id, true).await?;
        }
    }
    for channel_id in &armed {
        if !wanted.contains(channel_id.as_str()) {
            turn_in_channel(engine, guild_id, channel_id, false).await?;
        }
    }
    Ok(())
}
