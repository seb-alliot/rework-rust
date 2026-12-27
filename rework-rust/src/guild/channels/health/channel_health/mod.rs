//! `/api/dashboard/guilds/{guild_id}/channel-health`: the channels that carry
//! too many messages or too few, what the bot suggests doing about each, and
//! the thresholds it judges them with.
//!
//! Splitting a channel and archiving one stay with the bot, which changes them
//! on Discord.
mod sent_and_shown;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::{create_or_change, now, read_column};
use base_web::{request::JsonBody, response::Failure};
use entities_channels::{
    channel_health_alert as alert, channel_health_alert::ChannelHealthAlertStatus as AlertStatus,
    channel_health_config as settings,
};
use entities_servers::guild;
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    network::data_server,
};
use sent_and_shown::{Changes, alert_shown, channels_in, settings_as_json};

/// The module, and its section.
const CHANNEL_HEALTH: &str = "channel_health";

const MOST_WAITING: u64 = 50;

const MOST_OF_HISTORY: u64 = 100;

pub enum Doing {
    Reading,
    Writing,
}

pub async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<(), Failure> {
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

    let waiting: Vec<_> = waiting.iter().map(alert_shown).collect();
    let history: Vec<_> = history.iter().map(alert_shown).collect();
    Ok(Json(json!({
        "config": saved.as_ref().map(settings_as_json),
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

    let excluded = match body.get("excludedChannelIds") {
        None => None,
        Some(sent) => Some(channels_in(sent).ok_or_else(|| {
            let why = t("api.channel_health_excluded_invalid");
            Failure::refused(StatusCode::BAD_REQUEST, &why)
        })?),
    };
    let changes = Changes::sent(&body, excluded).map_err(|()| {
        let why = t("api.channel_health_invalid");
        Failure::refused(StatusCode::BAD_REQUEST, &why)
    })?;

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
            if let (None, Some(trap)) = (&changes.excluded_channel_ids, trap.flatten()) {
                row.excluded_channel_ids = Set(Some(vec![trap]));
            }
            row
        }
    };
    changes.apply(&mut row);
    let saved = if is_new {
        create_or_change(db, row, &[settings::Column::GuildId]).await?
    } else {
        row.update(db).await?
    };
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(settings_as_json(&saved)).into_response())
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
