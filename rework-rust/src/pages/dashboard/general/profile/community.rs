//! The member as the server knows them: what they wrote, when they came, the
//! events they took part in.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    dates::{day_or_dash, last_seen, time_since},
    figures::Figure,
    saved::{CommunityProfile, filled},
};
use pages_core::dashboard::shared::writing::translated_texts::{number, text};

const SECONDS_PER_MINUTE: f64 = 60.0;

/// What `components/profile/community.html` shows.
#[derive(Serialize)]
pub struct Community {
    figures: Vec<Figure>,
    bio: String,
    details: Vec<Detail>,
    roles: Vec<String>,
    events: Vec<Event>,
}

#[derive(Serialize)]
struct Detail {
    icon: &'static str,
    label: String,
    text: String,
}

#[derive(Serialize)]
struct Event {
    title: String,
    said: String,
    /// Nothing for an event without a score.
    score: Option<String>,
}

impl Community {
    pub fn of(profile: &CommunityProfile, zone: &Tz) -> Self {
        let joined = profile.guild_joined_at.as_ref();
        let minutes = profile.voice_time_seconds.unwrap_or(0.0) / SECONDS_PER_MINUTE;
        let detail = |icon, label: &str, value| Detail {
            icon,
            label: text(label),
            text: value,
        };
        Self {
            figures: vec![
                Figure::new(
                    "Messages".to_string(),
                    number(profile.message_count.unwrap_or(0.0) as i64),
                    text("pf_total_sent_pl"),
                ),
                Figure::new(
                    text("home_opt_voice"),
                    format!("{} min", minutes.round()),
                    text("pf_time_spent"),
                ),
                Figure::new(
                    text("home_mod_events_title"),
                    profile.event_participations.len().to_string(),
                    "Participations".to_string(),
                ),
                Figure::new(
                    text("pf_seniority"),
                    time_since(joined, zone),
                    text("pf_since_arrival"),
                ),
            ],
            bio: filled(&profile.bio)
                .map_or_else(|| text("pf_no_bio"), |bio| bio.trim().to_string()),
            details: vec![
                detail(
                    "user",
                    "pf_creation",
                    day_or_dash(profile.account_created_at.as_ref(), zone),
                ),
                detail("calendar", "pf_arrival", day_or_dash(joined, zone)),
                detail(
                    "clock",
                    "pf_last_seen",
                    last_seen(profile.last_seen_at.as_ref()),
                ),
            ],
            roles: profile.roles.iter().map(|role| role.name.clone()).collect(),
            events: profile
                .event_participations
                .iter()
                .map(|event| Event {
                    title: event.title.clone(),
                    said: format!(
                        "{} · {}",
                        event.kind,
                        day_or_dash(event.date.as_ref(), zone)
                    ),
                    score: event.score.map(|score| format!("{score} pts")),
                })
                .collect(),
        }
    }
}
