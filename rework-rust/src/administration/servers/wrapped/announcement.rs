//! `/api/admin/wrapped-announce`: the message that tells a server its Wrapped
//! is out. Sending it stays with the bot.
use std::collections::BTreeMap;

use runique::chrono::TimeDelta;
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{TARGET, server_in};
use base_database::{data_server::data_server, db::now};
use base_web::{request::GuildInPath, response::Failure};
use base_writing::format::iso_date;
use bot_administrators::{Admin, Decision};
use entities_wrapped_recaps::wrapped_announcement::{ActiveModel, Column, Entity, Model};
use guild_core::user::wrapped::date_set;

/// Nothing was sent, nor tried.
const NONE: &str = "NONE";
const MOST_SHOWN: u64 = 100;

/// 2026-12-25T09:00:00Z.
const DEFAULT_ANNOUNCE_AT: i64 = 1_798_189_200;
/// The bot announces during three days, and not after.
const WINDOW: TimeDelta = TimeDelta::hours(72);

/// When the bot starts to announce (`WRAPPED_ANNOUNCE_AT`).
static ANNOUNCE_AT: LazyLock<DateTime<Utc>> =
    LazyLock::new(|| date_set("WRAPPED_ANNOUNCE_AT", DEFAULT_ANNOUNCE_AT));

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownAnnouncement<'a> {
    pub guild_id: &'a str,
    pub status: &'a str,
    pub attempts: i32,
    pub reason: Option<&'a str>,
    pub channel_id: Option<&'a str>,
    pub message_id: Option<&'a str>,
    pub at: String,
}

fn announcement_as_json(row: &Model) -> ShownAnnouncement<'_> {
    ShownAnnouncement {
        guild_id: &row.guild_id,
        status: &row.status,
        attempts: row.attempts,
        reason: row.last_error.as_deref(),
        channel_id: row.sent_channel_id.as_deref(),
        message_id: row.message_id.as_deref(),
        at: iso_date(row.claimed_at.as_ref().unwrap_or(&row.updated_at)),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnouncementAnswer<'a> {
    pub announce_at: String,
    pub window_open: bool,
    pub counts: BTreeMap<&'a str, u32>,
    pub entries: Vec<ShownAnnouncement<'a>>,
}

/// `GET /api/admin/wrapped-announce/status`: the last announcements, and how
/// many of them are in each state.
pub async fn read_status(
    Extension(engine): Extension<AEngine>,
    _: Admin,
) -> Result<Response, Failure> {
    let rows = search!(Entity => Status ne NONE, desc UpdatedAt)
        .limit(MOST_SHOWN)
        .all(&engine.db)
        .await?;
    let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
    for row in &rows {
        *counts.entry(row.status.as_str()).or_default() += 1;
    }

    let moment = Utc::now();
    let is_open = moment >= *ANNOUNCE_AT && moment < *ANNOUNCE_AT + WINDOW;
    Ok(Json(AnnouncementAnswer {
        announce_at: iso_date(&ANNOUNCE_AT.naive_utc()),
        window_open: is_open,
        counts,
        entries: rows.iter().map(announcement_as_json).collect::<Vec<_>>(),
    })
    .into_response())
}

#[derive(Serialize)]
pub struct DeletedAnswer {
    pub deleted: u64,
}

/// `DELETE /api/admin/wrapped-announce/guilds/{guild_id}`: forgets what was
/// sent to a server, so that it can be announced again.
pub async fn forget(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(path): Path<GuildInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = server_in(path)?;
    let data_id = data_server(db, &guild_id).await;
    let forgotten = Entity::update_many()
        .set(ActiveModel {
            status: Set(NONE.to_string()),
            attempts: Set(0),
            claimed_at: Set(None),
            sent_at: Set(None),
            sent_channel_id: Set(None),
            message_id: Set(None),
            last_error: Set(None),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(&data_id))
        .filter(Column::Status.ne(NONE))
        .exec(db)
        .await?
        .rows_affected;

    let decision = Decision {
        action: "wrapped.announce.reset",
        target_type: Some(TARGET),
        target_id: Some(&guild_id),
        summary: "Journal de l'annonce du Wrapped effacé".to_string(),
        metadata: Some(json!({ "deleted": forgotten })),
    };
    admin.log_named(db, decision).await;
    Ok(Json(DeletedAnswer { deleted: forgotten }).into_response())
}
