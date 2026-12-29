//! How long a server is open: extending it by hand.
use runique::chrono::{Local, TimeDelta};
use runique::prelude::serde_json::json;
use runique::sea_orm::TransactionTrait;
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};

use super::{log, server_in, unknown};
use crate::activation_codes::{PERMANENT, minutes_in};
use base_database::db::now;
use base_web::{
    request::{GuildInPath, JsonBody},
    response::Failure,
};
use base_writing::{format::iso_date, sent_values::is_truthy};
use bot_administrators::Admin;
use entities_servers::guild;
use guild_core::save;

const MINUTES_PER_HOUR: i32 = 60;
const MINUTES_PER_DAY: i32 = 24 * MINUTES_PER_HOUR;

/// The minutes from `start` to `end`, a started one counted whole.
fn minutes_between(start: NaiveDateTime, end: NaiveDateTime) -> i64 {
    let milliseconds = (end - start).num_milliseconds().max(0);
    (milliseconds + 59_999) / 60_000
}

/// An access of so many `minutes` more, from its end when it is still to come:
/// no time already given is lost. The reminders start again.
pub(super) fn extended(
    ends_at: Option<NaiveDateTime>,
    minutes: i64,
    kind: &str,
) -> (guild::ActiveModel, NaiveDateTime) {
    let now = now();
    let start = ends_at.filter(|end| *end > now).unwrap_or(now);
    let end = start + TimeDelta::minutes(minutes);
    let length = i32::try_from(minutes_between(now, end)).unwrap_or(i32::MAX);
    let changes = guild::ActiveModel {
        access_type: Set(kind.to_string()),
        access_expires_at: Set(Some(end)),
        access_expired_at: Set(None),
        access_duration_minutes: Set(Some(length)),
        access_reminders_sent: Set(Some(Vec::new())),
        ..Default::default()
    };
    (changes, end)
}

/// The access without an end.
fn permanent() -> guild::ActiveModel {
    guild::ActiveModel {
        access_type: Set(PERMANENT.to_string()),
        access_expires_at: Set(None),
        access_expired_at: Set(None),
        access_duration_minutes: Set(None),
        access_reminders_sent: Set(Some(Vec::new())),
        ..Default::default()
    }
}

/// `1 jour 12 heures`: the two largest units of a length.
fn duration_text(minutes: i32) -> String {
    let count = |number: i32, unit: &str| {
        let plural = if number > 1 { "s" } else { "" };
        format!("{number} {unit}{plural}")
    };
    let (large, small) = if minutes < MINUTES_PER_HOUR {
        return count(minutes, "minute");
    } else if minutes < MINUTES_PER_DAY {
        (
            count(minutes / MINUTES_PER_HOUR, "heure"),
            (minutes % MINUTES_PER_HOUR, "minute"),
        )
    } else {
        (
            count(minutes / MINUTES_PER_DAY, "jour"),
            (minutes % MINUTES_PER_DAY / MINUTES_PER_HOUR, "heure"),
        )
    };
    match small {
        (0, _) => large,
        (number, unit) => format!("{large} {}", count(number, unit)),
    }
}

/// Extends the access of a server; its kind and its end once done, `None` for
/// a server the database doesn't know.
async fn extend_access(
    db: &ADb,
    guild_id: &str,
    minutes: i32,
    kind: Option<&str>,
) -> Result<Option<(String, Option<NaiveDateTime>)>, DbErr> {
    let transaction = db.begin().await?;
    // Two extensions at once add up.
    let current: Option<(String, Option<NaiveDateTime>)> = guild::Entity::find_by_id(guild_id)
        .select_only()
        .columns([guild::Column::AccessType, guild::Column::AccessExpiresAt])
        .lock_exclusive()
        .into_tuple()
        .one(&transaction)
        .await?;
    let Some((current_kind, ends_at)) = current else {
        return Ok(None);
    };
    let kind = match kind {
        Some(kind) => kind,
        // An access without an end isn't brought down to one that has one.
        None if current_kind == PERMANENT => return Ok(Some((current_kind, ends_at))),
        None => current_kind.as_str(),
    };
    let (changes, ends_at) = if kind == PERMANENT {
        (permanent(), None)
    } else {
        let (changes, end) = extended(ends_at, i64::from(minutes), kind);
        (changes, Some(end))
    };
    save(&transaction, guild_id, changes).await?;
    transaction.commit().await?;
    Ok(Some((kind.to_string(), ends_at)))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AccessAnswer {
    ok: bool,
    access_type: String,
    access_expires_at: Option<String>,
    minutes_left: Option<i64>,
    message: String,
}

/// `POST /api/admin/guilds/{guild_id}/access/extend`: `{ minutes,
/// accessType? }`.
pub async fn extend(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(path): Path<GuildInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let minutes = minutes_in(body.get("minutes"))?;
    let kind = match body.get("accessType").filter(|kind| is_truthy(kind)) {
        None => None,
        Some(sent) => {
            let kind = sent.as_str().unwrap_or_default().to_uppercase();
            if ![PERMANENT, "TRIAL", "SUBSCRIPTION"].contains(&kind.as_str()) {
                let why = t("api.access_type_invalid");
                return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
            }
            Some(kind)
        }
    };
    let guild_id = server_in(path)?;

    let extended = extend_access(db, &guild_id, minutes, kind.as_deref()).await?;
    let (kind, ends_at) = extended.ok_or_else(unknown)?;

    let end = ends_at.as_ref().map(iso_date);
    let summary = format!("Accès prolongé de {} ({kind})", duration_text(minutes));
    let metadata = json!({ "minutes": minutes, "accessType": kind, "accessExpiresAt": end });
    let action = "guild.access_extend";
    log(db, &admin, action, &guild_id, summary, Some(metadata)).await;
    let message = match ends_at {
        Some(ends_at) => {
            let local = ends_at.and_utc().with_timezone(&Local);
            let local = local.format("%d/%m/%Y %H:%M:%S").to_string();
            tf("api.access_extended_until", &[&local])
        }
        None => t("api.access_already_permanent").into_owned(),
    };
    Ok(Json(AccessAnswer {
        ok: true,
        access_type: kind,
        access_expires_at: end,
        minutes_left: ends_at.map(|ends_at| minutes_between(now(), ends_at)),
        message,
    })
    .into_response())
}
