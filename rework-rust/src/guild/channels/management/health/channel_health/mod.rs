//! `/api/dashboard/guilds/{guild_id}/channel-health`: the channels that carry
//! too many messages or too few, what the bot suggests doing about each, and
//! the thresholds it judges them with.
mod sent_and_shown;

use runique::{
    aliases::ADb,
    prelude::{serde_json::json, *},
    sea_orm::TransactionTrait,
    translation::t,
};

use base_database::db::create_or_change;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use entities_channels::{
    channel_health_alert as alert, channel_health_alert::ChannelHealthAlertStatus as AlertStatus,
    channel_health_archive as archive, channel_health_config as settings,
};
use entities_servers::guild;
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    hold_server,
    network::data_server,
};
use sent_and_shown::{alert_shown, archive_shown, channels_in};

pub use sent_and_shown::{Changes, settings_as_json};

/// The module, and its section.
pub const CHANNEL_HEALTH: &str = "channel_health";

const MOST_WAITING: u64 = 50;

const MOST_OF_HISTORY: u64 = 100;

const MOST_ARCHIVED: u64 = 100;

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
/// the latest hundred, decided or not, then the channels Kotbo archived.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let latest = || search!(alert::Entity => GuildId eq data_id.as_str(), desc CreatedAt);
    let waiting = latest()
        .filter(alert::Column::Status.eq(AlertStatus::Pending))
        .limit(MOST_WAITING)
        .all(db);
    let history = latest().limit(MOST_OF_HISTORY).all(db);
    // Each server of a network keeps its own settings.
    let saved = search!(settings::Entity => GuildId eq member.guild_id.as_str()).first(db);
    let archived = search!(
        archive::Entity => GuildId eq data_id.as_str(), RestoredAt isnull, desc ArchivedAt
    )
    .limit(MOST_ARCHIVED)
    .all(db);
    let (saved, waiting, history, archived) = tokio::try_join!(saved, waiting, history, archived)?;

    let waiting: Vec<_> = waiting.iter().map(alert_shown).collect();
    let history: Vec<_> = history.iter().map(alert_shown).collect();
    let archived: Vec<_> = archived.iter().map(archive_shown).collect();
    Ok(Json(json!({
        "config": saved.as_ref().map(settings_as_json),
        "pendingAlerts": waiting,
        "history": history,
        "archives": archived,
    }))
    .into_response())
}

/// `PUT /channel-health/config`: only what is sent changes.
pub async fn configure(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;
    let excluded = match body.get("excludedChannelIds") {
        None => None,
        Some(sent) => Some(channels_in(sent).ok_or_else(|| {
            let why = t("api.channel_health_excluded_invalid");
            Failure::wrong_saying(&why)
        })?),
    };
    let changes = Changes::sent(&body, excluded).ok_or_else(|| {
        let why = t("api.channel_health_invalid");
        Failure::wrong_saying(&why)
    })?;

    let saved = write(&engine, &member.guild_id, changes).await?;
    Ok(Json(settings_as_json(&saved)).into_response())
}

/// Writes the settings `changes` names. A server saving them for the first time leaves its
/// trap channel out of the analysis, unless it names the channels to leave out itself:
/// nobody writes there, on purpose.
pub async fn write(
    engine: &AEngine,
    guild_id: &str,
    changes: Changes,
) -> Result<settings::Model, DbErr> {
    let db = &engine.db;
    let transaction = db.begin().await?;
    hold_server(&transaction, guild_id).await?;
    let saved = settings::Entity::find_by_id(guild_id)
        .one(&transaction)
        .await?;
    let is_new = saved.is_none();
    let mut row: settings::ActiveModel = match saved {
        Some(saved) => saved.into(),
        None => {
            let trap: Option<Option<String>> = guild::Entity::find_by_id(guild_id)
                .select_only()
                .column(guild::Column::HoneypotChannelId)
                .into_tuple()
                .one(&transaction)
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
        create_or_change(&transaction, row, &[settings::Column::GuildId]).await?
    } else {
        row.update(&transaction).await?
    };
    transaction.commit().await?;
    forget_server_at_once(engine, guild_id).await;
    Ok(saved)
}
