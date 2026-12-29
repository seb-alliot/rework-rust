//! `GET /analytics/channels/{channel_id}?days=&tz=`: everything known of one
//! channel. Its settings, what happens there, who writes and when, its health,
//! what was deleted, and what changed on it.
mod activity;
mod content;
mod gone;
mod health;
mod messages;
mod settings;

use runique::chrono::{TimeDelta, Utc};
use runique::sea_orm::Condition;
use runique::{
    prelude::{serde_json::Value, *},
    translation::t,
    utils::aliases::ADb,
};

use crate::{
    Asked, discord_server, enter_to_read, kept_if, kept_or_read,
    reading::periods::{days_asked, text_asked},
};
use activity::ShownActivity;
use base_database::db::read_column;
use base_discord::server_content::channel_details;
use base_web::response::Failure;
use base_writing::format::{IsoDate, is_discord_id};
use content::ShownContent;
use entities_measures::audit_event as event;
use entities_servers::guild;
use gone::GoneChannel;
use guild_core::access::InGuild;
use guild_members::member_file::member_profile::reading_zone;
use health::ShownHealth;
use messages::{Contributors, Deletions, Heatmap};
use settings::ShownChannel;

const KEPT_SECONDS: u64 = 120;
const CHANGES_SHOWN: u64 = 15;
const CHANNEL: &str = "CHANNEL";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSheet {
    pub channel_id: String,
    pub period: i64,
    pub timezone: String,
    /// `null` once the channel is deleted: its figures stay.
    pub channel: Option<ShownChannel>,
    /// What is left of it once deleted.
    pub gone: Option<GoneChannel>,
    pub activity: ShownActivity,
    pub contributors: Contributors,
    pub heatmap: Heatmap,
    pub health: ShownHealth,
    pub moderation: Deletions,
    pub content: ShownContent,
    pub audit_trail: Vec<ShownChange>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownChange {
    pub id: String,
    pub event_type: String,
    pub executor_id: Option<String>,
    pub executor_name: Option<String>,
    pub changed_fields: Option<Vec<String>>,
    pub changes: Value,
    pub reason: Option<String>,
    pub created_at: IsoDate,
}

/// The channel read, and since when.
#[derive(Clone, Copy)]
struct Reading<'a> {
    db: &'a ADb,
    guild_id: &'a str,
    channel_id: &'a str,
    days: i64,
    since: NaiveDateTime,
}

/// `GET /analytics/channels/{channel_id}?days=&tz=`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path((_, channel_id)): Path<(String, String)>,
    Query(mut asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut asked).await?;
    if !is_discord_id(&channel_id) {
        let why = t("api.channel_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let guild_id = member.guild_id.as_str();
    let days = days_asked(&asked, "days", 30, 7, 90);
    let zone = reading_zone(db, guild_id, text_asked(&asked, "tz").unwrap_or_default()).await?;
    let cache_key = format!("guild:{guild_id}:analytics:channel:{channel_id}:{days}:{zone}");
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let of = Reading {
            db,
            guild_id,
            channel_id: &channel_id,
            days,
            since: Utc::now().naive_utc() - TimeDelta::days(days),
        };
        let ((server, answered), details, is_logged) = tokio::join!(
            discord_server(guild_id),
            channel_details::read(guild_id, &channel_id),
            read_column::<guild::Entity, bool>(
                db,
                guild::Column::MessageLoggingEnabled,
                (guild::Column::Id, guild_id),
            ),
        );
        let server = (*server).as_ref();
        let answered = answered && details.is_ok();
        let details = details.ok().flatten();
        let is_logged = is_logged?.unwrap_or(false);

        let activity = activity::read(of).await?;
        let (health, (contributors, heatmap), moderation, content, audit_trail) = tokio::try_join!(
            health::read(of, &activity.totals),
            messages::people(of, is_logged, zone),
            messages::deletions(of, is_logged),
            content::read(of, is_logged, server, details.as_ref()),
            changes(of),
        )?;
        let (channel, gone) = match &details {
            Some(details) => {
                let channel = settings::shown(&engine, of, server, details).await;
                (Some(channel), None)
            }
            None => (None, Some(gone::read(of).await?)),
        };
        let sheet = ShownSheet {
            channel_id: channel_id.clone(),
            period: days,
            timezone: zone.to_string(),
            channel,
            gone,
            activity,
            contributors,
            heatmap,
            health,
            moderation,
            content,
            audit_trail,
        };
        kept_if(&sheet, answered)
    })
    .await
}

/// The last changes of the channel itself, and what happened in it.
async fn changes(of: Reading<'_>) -> Result<Vec<ShownChange>, DbErr> {
    let about = Condition::any()
        .add(event::Column::ChannelId.eq(of.channel_id))
        .add(
            Condition::all()
                .add(event::Column::TargetId.eq(of.channel_id))
                .add(event::Column::TargetType.eq(CHANNEL)),
        );
    let events = search!(event::Entity => GuildId eq of.guild_id, desc CreatedAt)
        .filter(about)
        .limit(CHANGES_SHOWN)
        .all(of.db)
        .await?;
    Ok(events
        .into_iter()
        .map(|event| ShownChange {
            id: event.id,
            event_type: event.event_type,
            executor_id: event.executor_id,
            executor_name: event.executor_name,
            changed_fields: event.changed_fields,
            changes: event.changes,
            reason: event.reason,
            created_at: IsoDate(event.created_at),
        })
        .collect())
}
