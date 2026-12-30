//! `PUT /logs/event-configs`: which events are published, and in which channel.
use runique::{
    aliases::ADb,
    prelude::{
        sea_query::OnConflict,
        serde_json::{Value, json},
        *,
    },
};

use super::{channel_sent, enter, refused, refused_about, takes_journals};
use crate::formulaires::EVENT_TYPES;
use base_bot::told::after_write::{NATIVE_AUTOMOD, tell_bot};
use base_database::db::now;
use base_redis::{native_rules, shared_with_bot::forget_server_at_once};
use base_web::{request::JsonBody, response::Failure};
use entities_servers::guild_log_event_config::{ActiveModel, Column, Entity};
use guild_core::{
    access::{InGuild, Own},
    journal,
};

/// Published by Discord itself, in the channel each of its rules names.
const BY_DISCORD: &str = "automod_native_alert";

struct Setting {
    kind: &'static str,
    enabled: bool,
    channel_id: Option<String>,
}

/// By event, whether it is published and where.
type Before = HashMap<String, (bool, Option<String>)>;

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let changed = save(&engine, &member, &sent).await?;
    Ok(Json(json!({ "ok": true, "changed": changed })).into_response())
}

/// Saves the `configs` sent and gives how many changed.
pub async fn save(engine: &AEngine, member: &InGuild, sent: &Value) -> Result<usize, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    enter(db, member).await?;
    let sent = sent.get("configs").and_then(Value::as_array);
    let sent = sent.ok_or_else(|| refused("api.log_events_malformed"))?;
    let before = saved(db, guild_id).await?;
    let mut settings = read(sent)?;
    // Only a channel that changes is checked: one deleted from Discord must not hold
    // back the other events, sent as they were.
    for setting in &settings {
        let Some(channel_id) = &setting.channel_id else {
            continue;
        };
        let kept = before
            .get(setting.kind)
            .and_then(|(_, channel)| channel.as_ref());
        if kept != Some(channel_id) && !takes_journals(guild_id, channel_id).await? {
            return Err(refused_about("api.log_event_channel_wrong", setting.kind));
        }
    }
    settings.retain(|setting| {
        before.get(setting.kind).is_none_or(|(enabled, channel)| {
            *enabled != setting.enabled || *channel != setting.channel_id
        })
    });
    if settings.is_empty() {
        return Ok(0);
    }

    let rows = settings.iter().map(|setting| ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(guild_id.to_string()),
        event_type: Set(setting.kind.to_string()),
        enabled: Set(setting.enabled),
        channel_id: Set(setting.channel_id.clone()),
        created_at: Set(now()),
        updated_at: Set(now()),
    });
    let written = [Column::Enabled, Column::ChannelId, Column::UpdatedAt];
    Entity::insert_many(rows)
        .on_conflict(
            OnConflict::columns([Column::GuildId, Column::EventType])
                .update_columns(written)
                .to_owned(),
        )
        .exec_without_returning(db)
        .await?;

    forget_server_at_once(engine, guild_id).await;
    if settings.iter().any(|setting| setting.kind == BY_DISCORD) {
        tell_bot(guild_id, NATIVE_AUTOMOD);
        native_rules::copy_filters(engine, guild_id);
    }
    let action = "Mise à jour configuration logs granulaires";
    let details = told(&settings, &before);
    journal::note_by_hand(db, member, "Logs", action, &details).await;
    Ok(settings.len())
}

async fn saved(db: &ADb, guild_id: &str) -> Result<Before, DbErr> {
    let rows: Vec<(String, bool, Option<String>)> = search!(Entity => GuildId eq guild_id)
        .into_select()
        .select_only()
        .columns([Column::EventType, Column::Enabled, Column::ChannelId])
        .into_tuple()
        .all(db)
        .await?;
    let rows = rows.into_iter();
    Ok(rows
        .map(|(kind, on, channel)| (kind, (on, channel)))
        .collect())
}

fn read(sent: &[Value]) -> Result<Vec<Setting>, Failure> {
    let mut settings: Vec<Setting> = Vec::new();
    for sent in sent {
        let asked = sent.get("eventType").and_then(Value::as_str);
        let kind = EVENT_TYPES.into_iter().find(|kind| asked == Some(*kind));
        let kind =
            kind.ok_or_else(|| refused_about("api.log_event_unknown", asked.unwrap_or_default()))?;
        if settings.iter().any(|setting| setting.kind == kind) {
            return Err(refused_about("api.log_event_twice", kind));
        }
        let enabled = sent.get("enabled").and_then(Value::as_bool);
        settings.push(Setting {
            kind,
            enabled: enabled.ok_or_else(|| refused_about("api.log_event_not_switch", kind))?,
            channel_id: channel_sent(sent.get("channelId")),
        });
    }
    Ok(settings)
}

/// What changed, for the journal.
fn told(settings: &[Setting], before: &Before) -> String {
    let was = |setting: &Setting| before.get(setting.kind).cloned().unwrap_or_default();
    let named = |label: &str, wanted: &dyn Fn(&Setting) -> bool| {
        let kinds: Vec<&str> = settings
            .iter()
            .filter(|setting| wanted(setting))
            .map(|setting| setting.kind)
            .collect();
        (!kinds.is_empty()).then(|| format!("{label} : {}", kinds.join(", ")))
    };
    let parts = [
        named("Activés", &|setting| setting.enabled && !was(setting).0),
        named("Coupés", &|setting| !setting.enabled),
        named("Salon modifié", &|setting| {
            setting.enabled && was(setting).1 != setting.channel_id
        }),
    ];
    let parts: Vec<String> = parts.into_iter().flatten().collect();
    if parts.is_empty() {
        return "Configuration par événement mise à jour.".to_string();
    }
    parts.join(" | ")
}
