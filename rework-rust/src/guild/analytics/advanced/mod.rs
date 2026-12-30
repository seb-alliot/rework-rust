//! `GET /analytics/advanced?section=`: the long calculations of the
//! statistics, one section at a time (the bot's `advancedAnalyticsService`).
//! They are read from the database alone and kept in Redis under the bot's
//! own keys.
mod activity;
mod channels;
mod churn;
mod moderation;
mod retention;
mod social;
mod words;

use runique::chrono::TimeDelta;
use runique::{prelude::*, translation::tf};

use super::{Asked, enter_paid_analysis, kept_or_read, rounded, to_keep};
use crate::{
    activity::activity_heatmap::reading_zone,
    reading::periods::{key, moved, text_asked, today},
};
use base_database::db::now;
use base_web::response::Failure;
use entities_sanctions::sanction;
use entities_servers::member_profile as profile;
use guild_core::{
    access::InGuild,
    network::{data_server, data_server_of},
};

const SECTIONS: [&str; 7] = [
    "retention",
    "activity",
    "churn",
    "channels",
    "social",
    "words",
    "moderation",
];
/// These two add up thirty days of recorded messages: by far the heaviest,
/// and half an hour changes nothing to such a window.
const RECORDED_MESSAGES_KEPT_SECONDS: u64 = 1800;
const KEPT_SECONDS: u64 = 300;

/// The server read: its counters stay its own, its members are those of its network,
/// and so are its sanctions unless it keeps them to itself.
struct Reading<'a> {
    db: &'a ADb,
    guild_id: &'a str,
    data_id: &'a str,
    sanction_data_id: &'a str,
}

/// `GET /analytics/advanced?section=&tz=`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    let section = text_asked(&asked, "section").unwrap_or_default();
    if !SECTIONS.contains(&section) {
        let why = tf("api.analytics_section_invalid", &[SECTIONS.join(", ")]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let guild_id = member.guild_id.as_str();
    let zone = reading_zone(db, guild_id, text_asked(&asked, "tz")).await?;
    let seconds = match section {
        "social" | "channels" => RECORDED_MESSAGES_KEPT_SECONDS,
        _ => KEPT_SECONDS,
    };
    let cache_key = format!(
        "guild:{guild_id}:analytics:advanced:{section}:{}",
        zone.name()
    );
    kept_or_read(&engine, &cache_key, seconds, async {
        let data_id = data_server(db, guild_id).await;
        let sanction_data_id = data_server_of(db, guild_id, sanction::Entity).await;
        let reading = Reading {
            db,
            guild_id,
            data_id: &data_id,
            sanction_data_id: &sanction_data_id,
        };
        match section {
            "retention" => to_keep(&retention::read(&reading).await?),
            "activity" => to_keep(&activity::read(&reading).await?),
            "churn" => to_keep(&churn::read(&reading).await?),
            "channels" => to_keep(&channels::read(&reading).await?),
            "social" => social::read(&reading).await,
            "words" => to_keep(&words::read(&reading).await?),
            _ => to_keep(&moderation::read(&reading, zone).await?),
        }
    })
    .await
}

/// The key of the counters kept `days` days ago.
fn key_days_ago(days: i64) -> String {
    key(moved(today(), -days))
}

/// The instant `days` days ago, in UTC.
fn days_ago(days: i64) -> NaiveDateTime {
    now() - TimeDelta::days(days)
}

/// The share of `whole` that `part` is, in whole percent.
fn percent(part: i64, whole: i64) -> i64 {
    rounded(part as f64 / whole as f64 * 100.0) as i64
}

/// How far `current` is from `previous`, in whole percent; 100 for what
/// starts from nothing.
fn change(current: f64, previous: f64) -> i64 {
    if previous > 0.0 {
        rounded((current - previous) / previous * 100.0) as i64
    } else if current > 0.0 {
        100
    } else {
        0
    }
}

/// The middle value, `None` without any.
fn median(mut values: Vec<i64>) -> Option<i64> {
    values.sort_unstable();
    let middle = values.len() / 2;
    let upper = *values.get(middle)?;
    if values.len() % 2 == 1 {
        return Some(upper);
    }
    let lower = values[middle - 1];
    Some(rounded((lower + upper) as f64 / 2.0) as i64)
}

/// A member's name and picture, as their profile keeps them.
struct Profile {
    name: Option<String>,
    avatar_url: Option<String>,
}

/// The profiles of `user_ids`; with `present_only`, those who left are out.
async fn profiles(
    reading: &Reading<'_>,
    user_ids: &[&str],
    present_only: bool,
) -> Result<HashMap<String, Profile>, DbErr> {
    if user_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let mut asked = search!(profile::Entity => GuildId eq reading.data_id, UserId in (user_ids))
        .into_select()
        .select_only()
        .columns([
            profile::Column::UserId,
            profile::Column::DisplayName,
            profile::Column::Username,
            profile::Column::AvatarUrl,
        ]);
    if present_only {
        asked = asked.filter(profile::Column::GuildLeftAt.is_null());
    }
    let rows = asked
        .into_tuple::<(String, Option<String>, Option<String>, Option<String>)>()
        .all(reading.db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(user_id, shown, username, avatar_url)| {
            let name = shown.or(username);
            (user_id, Profile { name, avatar_url })
        })
        .collect())
}
