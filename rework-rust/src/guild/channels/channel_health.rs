//! `/api/dashboard/guilds/{guild_id}/channel-health`: the channels that carry
//! too many messages or too few, what the bot suggests doing about each, and
//! the thresholds it judges them with.
//!
//! Splitting a channel and archiving one stay with the bot, which changes them
//! on Discord.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use crate::guild::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    network::data_server,
};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::{create_or_change, now, read_column},
        format::iso_date,
        request::JsonBody,
        response::Failure,
    },
    entities::{
        channel_health_alert::{self as alert, ChannelHealthAlertStatus as AlertStatus},
        channel_health_config as settings, guild,
    },
};

/// The module, and its section.
const CHANNEL_HEALTH: &str = "channel_health";

const MOST_WAITING: u64 = 50;
const MOST_OF_HISTORY: u64 = 100;

pub(super) enum Doing {
    Reading,
    Writing,
}

pub(super) async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<(), Failure> {
    let rights = Sections::of(db, member, CHANNEL_HEALTH)
        .await?
        .rights(CHANNEL_HEALTH);
    if member.access.can_manage_settings() {
        return Ok(());
    }
    let (is_allowed, refusal) = match doing {
        Doing::Reading => (rights.can_view, sections::closed(CHANNEL_HEALTH)),
        Doing::Writing => (rights.can_configure, sections::admins_only()),
    };
    if is_allowed { Ok(()) } else { Err(refusal) }
}

/// `GET /channel-health`: the settings, the alerts waiting for a decision and
/// the latest hundred, decided or not.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let latest = || {
        alert::Entity::find()
            .filter(alert::Column::GuildId.eq(data_id.as_str()))
            .order_by_desc(alert::Column::CreatedAt)
    };
    let waiting = latest()
        .filter(alert::Column::Status.eq(AlertStatus::Pending))
        .limit(MOST_WAITING)
        .all(db);
    let history = latest().limit(MOST_OF_HISTORY).all(db);
    // Each server of a network keeps its own settings.
    let saved = settings::Entity::find_by_id(member.guild_id.as_str()).one(db);
    let (saved, waiting, history) = tokio::try_join!(saved, waiting, history)?;

    let waiting: Vec<Value> = waiting.iter().map(alert_shown).collect();
    let history: Vec<Value> = history.iter().map(alert_shown).collect();
    Ok(Json(json!({
        "config": saved.as_ref().map(shown),
        "pendingAlerts": waiting,
        "history": history,
    }))
    .into_response())
}

/// `PUT /channel-health/config`: only what is sent changes. A server saving
/// its settings for the first time leaves its trap channel out of the
/// analysis, unless it sends the channels to leave out itself: nobody writes
/// there, on purpose.
pub async fn configure(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let guild_id = member.guild_id.as_str();

    let sent = Sent(&body);
    let invalid = || Failure::refused(StatusCode::BAD_REQUEST, &t("api.channel_health_invalid"));
    let excluded = match body.get("excludedChannelIds") {
        None => None,
        Some(sent) => Some(channels_in(sent).ok_or_else(|| {
            let why = t("api.channel_health_excluded_invalid");
            Failure::refused(StatusCode::BAD_REQUEST, &why)
        })?),
    };
    let enabled = sent.switch("enabled").map_err(|()| invalid())?;
    let alert_channel_id = sent
        .text_or_none("alertChannelId")
        .map_err(|()| invalid())?;
    let split_mode = sent.text("splitMode").map_err(|()| invalid())?;
    let archive_mode = sent.text("archiveMode").map_err(|()| invalid())?;
    let analysis_period_days = sent.whole("analysisPeriodDays").map_err(|()| invalid())?;
    let overload_msg_per_hour = sent.whole("overloadMsgPerHour").map_err(|()| invalid())?;
    let overload_unique_users = sent.whole("overloadUniqueUsers").map_err(|()| invalid())?;
    let underused_msg_per_day = sent.whole("underusedMsgPerDay").map_err(|()| invalid())?;
    let underused_unique_users = sent.whole("underusedUniqueUsers").map_err(|()| invalid())?;
    let dead_msg_per_week = sent.whole("deadMsgPerWeek").map_err(|()| invalid())?;
    let archive_category_id = sent
        .text_or_none("archiveCategoryId")
        .map_err(|()| invalid())?;
    let split_name_template = sent.text("splitNameTemplate").map_err(|()| invalid())?;
    let weekly_digest_enabled = sent.switch("weeklyDigestEnabled").map_err(|()| invalid())?;
    let weekly_digest_day = sent.whole("weeklyDigestDay").map_err(|()| invalid())?;

    let saved = settings::Entity::find_by_id(guild_id).one(db).await?;
    let is_new = saved.is_none();
    let mut row: settings::ActiveModel = match saved {
        Some(saved) => saved.into(),
        None => {
            let trap: Option<Option<String>> = read_column::<guild::Entity, _>(
                db,
                guild::Column::HoneypotChannelId,
                (guild::Column::Id, guild_id),
            )
            .await?;
            let mut row = settings::ActiveModel {
                guild_id: Set(guild_id.to_string()),
                ..Default::default()
            };
            if let (None, Some(trap)) = (&excluded, trap.flatten()) {
                row.excluded_channel_ids = Set(Some(vec![trap]));
            }
            row
        }
    };
    if let Some(enabled) = enabled {
        row.enabled = Set(enabled);
    }
    if let Some(channel) = alert_channel_id {
        row.alert_channel_id = Set(channel);
    }
    if let Some(mode) = split_mode {
        row.split_mode = Set(mode);
    }
    if let Some(mode) = archive_mode {
        row.archive_mode = Set(mode);
    }
    if let Some(days) = analysis_period_days {
        row.analysis_period_days = Set(days);
    }
    if let Some(messages) = overload_msg_per_hour {
        row.overload_msg_per_hour = Set(messages);
    }
    if let Some(members) = overload_unique_users {
        row.overload_unique_users = Set(members);
    }
    if let Some(messages) = underused_msg_per_day {
        row.underused_msg_per_day = Set(messages);
    }
    if let Some(members) = underused_unique_users {
        row.underused_unique_users = Set(members);
    }
    if let Some(messages) = dead_msg_per_week {
        row.dead_msg_per_week = Set(messages);
    }
    if let Some(excluded) = excluded {
        row.excluded_channel_ids = Set(Some(excluded));
    }
    if let Some(category) = archive_category_id {
        row.archive_category_id = Set(category);
    }
    if let Some(template) = split_name_template {
        row.split_name_template = Set(template);
    }
    if let Some(enabled) = weekly_digest_enabled {
        row.weekly_digest_enabled = Set(enabled);
    }
    if let Some(day) = weekly_digest_day {
        row.weekly_digest_day = Set(day);
    }
    let saved = if is_new {
        create_or_change(db, row, &[settings::Column::GuildId]).await?
    } else {
        row.update(db).await?
    };
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(shown(&saved)).into_response())
}

#[derive(Deserialize)]
pub struct AlertInPath {
    alert_id: String,
}

/// `POST /channel-health/alerts/{alert_id}/resolve`: `{ action, note? }`, the
/// suggestion was `APPLIED` or `DISMISSED`.
pub async fn resolve(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(AlertInPath { alert_id }): Path<AlertInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let status = match body.get("action").and_then(Value::as_str) {
        Some("APPLIED") => AlertStatus::Applied,
        Some("DISMISSED") => AlertStatus::Dismissed,
        _ => {
            let why = t("api.channel_health_action_invalid");
            return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
        }
    };
    let note = body.get("note").and_then(Value::as_str);

    let at = now();
    let mut changes = alert::ActiveModel {
        status: Set(status),
        resolved_by: Set(Some(member.session.user_id.clone())),
        resolved_at: Set(Some(at)),
        updated_at: Set(at),
        ..Default::default()
    };
    if let Some(note) = note {
        changes.resolved_note = Set(Some(note.to_string()));
    }
    // Another server's alert isn't found: it could be resolved from here
    // otherwise.
    let resolved = alert::Entity::update_many()
        .set(changes)
        .filter(alert::Column::Id.eq(alert_id))
        .filter(alert::Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    if resolved.rows_affected == 0 {
        let why = t("api.channel_health_alert_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// What a write sends. Each reader gives `None` for what wasn't sent and
/// `Err` for a value of another type than its setting.
struct Sent<'a>(&'a Value);

impl Sent<'_> {
    fn switch(&self, name: &str) -> Result<Option<bool>, ()> {
        self.0
            .get(name)
            .map(|sent| sent.as_bool().ok_or(()))
            .transpose()
    }

    fn text(&self, name: &str) -> Result<Option<String>, ()> {
        let sent = self.0.get(name);
        sent.map(|sent| sent.as_str().map(str::to_string).ok_or(()))
            .transpose()
    }

    /// A text that `null` empties.
    fn text_or_none(&self, name: &str) -> Result<Option<Option<String>>, ()> {
        match self.0.get(name) {
            None => Ok(None),
            Some(Value::Null) => Ok(Some(None)),
            Some(sent) => Ok(Some(Some(sent.as_str().ok_or(())?.to_string()))),
        }
    }

    fn whole(&self, name: &str) -> Result<Option<i32>, ()> {
        let sent = self.0.get(name);
        sent.map(|sent| {
            let number = sent.as_i64().ok_or(())?;
            i32::try_from(number).map_err(|_| ())
        })
        .transpose()
    }
}

/// The channels `sent` lists, each once; `None` when it isn't a list of texts.
fn channels_in(sent: &Value) -> Option<Vec<String>> {
    let mut channels: Vec<String> = Vec::new();
    for channel in sent.as_array()? {
        let channel = channel.as_str()?;
        if !channels.iter().any(|known| known == channel) {
            channels.push(channel.to_string());
        }
    }
    Some(channels)
}

fn shown(settings: &settings::Model) -> Value {
    json!({
        "guildId": settings.guild_id,
        "enabled": settings.enabled,
        "alertChannelId": settings.alert_channel_id,
        "splitMode": settings.split_mode,
        "archiveMode": settings.archive_mode,
        "analysisPeriodDays": settings.analysis_period_days,
        "overloadMsgPerHour": settings.overload_msg_per_hour,
        "overloadUniqueUsers": settings.overload_unique_users,
        "underusedMsgPerDay": settings.underused_msg_per_day,
        "underusedUniqueUsers": settings.underused_unique_users,
        "deadMsgPerWeek": settings.dead_msg_per_week,
        "excludedChannelIds": settings.excluded_channel_ids.as_deref().unwrap_or_default(),
        "archiveCategoryId": settings.archive_category_id,
        "splitNameTemplate": settings.split_name_template,
        "weeklyDigestEnabled": settings.weekly_digest_enabled,
        "weeklyDigestDay": settings.weekly_digest_day,
        "createdAt": iso_date(&settings.created_at),
        "updatedAt": iso_date(&settings.updated_at),
    })
}

fn alert_shown(alert: &alert::Model) -> Value {
    json!({
        "id": alert.id,
        "guildId": alert.guild_id,
        "channelId": alert.channel_id,
        "channelName": alert.channel_name,
        "type": alert.kind.db_value(),
        "status": alert.status.db_value(),
        "avgMsgPerHour": alert.avg_msg_per_hour,
        "avgMsgPerDay": alert.avg_msg_per_day,
        "uniqueUsersAvg": alert.unique_users_avg,
        "peakHour": alert.peak_hour,
        "analysisPeriod": alert.analysis_period,
        "confidence": alert.confidence,
        "reason": alert.reason,
        "details": alert.details,
        "mergeTargetChannelId": alert.merge_target_channel_id,
        "mergeTargetChannelName": alert.merge_target_channel_name,
        "resultChannelId": alert.result_channel_id,
        "resolvedBy": alert.resolved_by,
        "resolvedAt": alert.resolved_at.as_ref().map(iso_date),
        "resolvedNote": alert.resolved_note,
        "createdAt": iso_date(&alert.created_at),
        "updatedAt": iso_date(&alert.updated_at),
    })
}
