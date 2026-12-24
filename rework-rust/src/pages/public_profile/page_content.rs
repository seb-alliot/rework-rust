//! What the page shows of what is asked.
use runique::prelude::*;

use super::{DAYS_TOLD_AGO, MINUTES_PER_DAY, bot_answers::Profile, file_of};
use pages_core::dashboard::shared::{
    people::boost_badges::BoostBadge,
    writing::translated_texts::{Texts, number, text, text_with},
};

/// What `pages/public_profile.html` shows.
#[derive(Serialize)]
pub(super) struct ProfilePage {
    /// Why there is no profile to show.
    pub(super) refusal: Option<String>,
    pub(super) profile: Option<Shown>,
    /// Where a visitor signs in, to come back here.
    pub(super) sign_in: Option<String>,
    pub(super) text: Texts,
}

#[derive(Serialize)]
pub(super) struct Shown {
    name: String,
    username: String,
    initial: String,
    avatar: Option<String>,
    banner: Option<String>,
    badge: Option<BoostBadge>,
    is_private: bool,
    is_own: bool,
    stats: Vec<Stat>,
    bio: String,
    file: Vec<Line>,
    roles: Vec<String>,
    events: Vec<Event>,
}

#[derive(Serialize)]
struct Stat {
    label: String,
    value: String,
}

/// A line of the file: a date the browser writes where it is, with a text
/// after it, or a text alone.
#[derive(Serialize)]
pub(super) struct Line {
    pub(super) icon: &'static str,
    pub(super) label: String,
    pub(super) date: Option<Day>,
    pub(super) value: String,
}

#[derive(Serialize)]
pub(super) struct Day {
    /// The instant, in ISO.
    at: String,
    /// `2026-12-05`, shown until the script writes it.
    plain: String,
    /// `long`: `05 décembre 2026`; `short`: `5 déc. 2026`.
    form: &'static str,
}

#[derive(Serialize)]
struct Event {
    title: String,
    kind: String,
    date: Option<Day>,
    points: String,
}

pub(super) fn long_day(date: &DateTime<Utc>) -> Day {
    Day {
        at: date.to_rfc3339(),
        plain: date.format("%Y-%m-%d").to_string(),
        form: "long",
    }
}

impl Shown {
    pub(super) fn of(profile: Profile, is_own: bool) -> Self {
        let filled = |text: &Option<String>| text.clone().filter(|text| !text.trim().is_empty());
        let username = profile.username.clone().unwrap_or_default();
        let name = filled(&profile.display_name)
            .or_else(|| filled(&profile.username))
            .unwrap_or_default();
        let minutes = (profile.voice_time_seconds.unwrap_or(0.0) / 60.0).round() as i64;
        let stat = |label: &str, value: String| Stat {
            label: text(label),
            value,
        };
        let stats = vec![
            stat("ppf_messages", number(profile.message_count.unwrap_or(0))),
            stat(
                "ppf_voice",
                text_with("ppf_minutes", &[("count", &minutes.to_string())]),
            ),
            stat("ppf_events", profile.event_participations.len().to_string()),
            stat(
                "ppf_tenure",
                profile
                    .guild_joined_at
                    .as_ref()
                    .map_or_else(|| text("ppf_unknown"), tenure),
            ),
        ];
        Self {
            initial: name
                .chars()
                .next()
                .map(|first| first.to_uppercase().to_string())
                .unwrap_or_default(),
            // The page's policy refuses the images of anyone but Discord.
            avatar: filled(&profile.avatar).filter(|url| is_shown_avatar(url)),
            banner: filled(&profile.banner).filter(|url| url.starts_with("https://")),
            badge: profile.boosting_since.map(BoostBadge::since),
            is_private: profile.is_private,
            is_own,
            stats,
            bio: filled(&profile.bio)
                .map_or_else(|| text("ppf_no_bio"), |bio| bio.trim().to_string()),
            file: file_of(&profile),
            roles: profile.roles.into_iter().map(|role| role.name).collect(),
            events: profile
                .event_participations
                .iter()
                .map(|event| Event {
                    title: event.title.clone(),
                    kind: event.kind.clone(),
                    date: event.date.as_ref().map(long_day),
                    points: text_with("ppf_points", &[("count", &event.score.to_string())]),
                })
                .collect(),
            name,
            username,
        }
    }
}

/// Discord's own avatar for who has none is the same for everybody: the
/// initial is shown instead.
fn is_shown_avatar(url: &str) -> bool {
    url.starts_with("https://") && !url.contains("/embed/avatars/")
}

/// As `boostMonths` of `packages/contracts/src/types/boosts.ts`.
pub(super) fn months_since(since: &DateTime<Utc>) -> String {
    use chrono::Datelike;
    let now = Utc::now();
    let months = (now.year() - since.year()) * 12 + now.month() as i32 - since.month() as i32;
    (months - i32::from(now.day() < since.day()))
        .max(0)
        .to_string()
}

/// `8 mois`, `1 an(s)`: how long they have been on the server.
fn tenure(joined: &DateTime<Utc>) -> String {
    let days = (Utc::now() - *joined).num_days().max(0);
    let (name, count) = if days < 31 {
        ("sx_tenure_days", days)
    } else if days < 365 {
        ("sx_tenure_months", (days as f64 / 30.4).floor() as i64)
    } else {
        ("sx_tenure_years", days / 365)
    };
    text_with(name, &[("n", &count.to_string())])
}

/// `il y a 3 j`, then the date after a month.
pub(super) fn last_seen(seen: &DateTime<Utc>) -> (Option<Day>, String) {
    let elapsed = (Utc::now() - *seen).num_seconds() as f64 / 60.0;
    let minutes = (elapsed.abs().round() as i64).max(1);
    if minutes >= MINUTES_PER_DAY * DAYS_TOLD_AGO {
        let day = Day {
            form: "short",
            ..long_day(seen)
        };
        return (Some(day), String::new());
    }
    let (name, count) = if minutes < 60 {
        ("sx_unit_min", minutes)
    } else if minutes < MINUTES_PER_DAY {
        ("sx_unit_hour", (minutes as f64 / 60.0).round() as i64)
    } else {
        (
            "sx_unit_day",
            (minutes as f64 / MINUTES_PER_DAY as f64).round() as i64,
        )
    };
    let unit = text_with(name, &[("n", &count.to_string())]);
    let told = if elapsed < 0.0 { "sx_in" } else { "sx_ago" };
    (None, text_with(told, &[("d", &unit)]))
}
