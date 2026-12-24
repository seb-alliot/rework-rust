//! The tournaments of the server, the running ones first.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    answer::{Answer, Listed, Status},
    labels::{phase_summary, status_of, text_of},
};
use pages_core::dashboard::shared::writing::translated_texts::{day_and_time, text, text_with};

#[derive(Serialize)]
pub struct List {
    /// The bot answered.
    is_known: bool,
    can_create_events: Option<bool>,
    groups: Vec<Group>,
}

#[derive(Serialize)]
struct Group {
    id: &'static str,
    title: String,
    cards: Vec<Card>,
}

#[derive(Serialize)]
struct Card {
    href: String,
    title: String,
    status: String,
    tone: &'static str,
    phases: Vec<String>,
    entrants: String,
    /// Only for those to come.
    date: Option<String>,
    interested: Option<String>,
    progress: Option<Progress>,
    champion: Option<String>,
}

#[derive(Serialize)]
struct Progress {
    label: String,
    played: i64,
    total: i64,
}

/// Members interested in the Discord event.
pub fn interested_text(count: i64) -> String {
    text_of("discord_events_interested", &[("count", count)])
}

impl List {
    pub fn of(answer: Option<Answer>, address: &str, zone: &Tz) -> Self {
        let is_known = answer.is_some();
        let can_create_events = answer.as_ref().and_then(|answer| answer.can_create_events);
        let mut running = Vec::new();
        let mut upcoming = Vec::new();
        let mut over = Vec::new();
        for listed in answer.into_iter().flat_map(|answer| answer.tournaments) {
            match listed.tournament.status {
                Status::Running => running.push(listed),
                Status::Draft | Status::Registration => upcoming.push(listed),
                Status::Finished | Status::Cancelled => over.push(listed),
            }
        }
        // The dated ones first, the next to start at the top.
        upcoming.sort_by_key(|listed| {
            let date = listed.tournament.scheduled_at;
            date.map_or(i64::MAX, |date| date.timestamp())
        });
        let groups = [
            ("running", "trn_group_running", running),
            ("upcoming", "trn_group_upcoming", upcoming),
            ("over", "trn_group_over", over),
        ];
        Self {
            is_known,
            can_create_events,
            groups: groups
                .into_iter()
                .filter(|(_, _, listed)| !listed.is_empty())
                .map(|(id, title, listed)| Group {
                    id,
                    title: format!("{} ({})", text(title), listed.len()),
                    cards: listed
                        .into_iter()
                        .map(|listed| Card::of(listed, address, zone))
                        .collect(),
                })
                .collect(),
        }
    }
}

impl Card {
    fn of(listed: Listed, address: &str, zone: &Tz) -> Self {
        let Listed {
            tournament,
            entrant_count,
            progress,
            champion,
            interested,
        } = listed;
        let (status, tone) = status_of(tournament.status);
        let phases = tournament.phases.iter().enumerate();
        Self {
            href: format!("{address}?t={}", tournament.id),
            status,
            tone,
            phases: phases
                .map(|(index, phase)| format!("{}. {}", index + 1, phase_summary(phase)))
                .collect(),
            entrants: if tournament.max_entrants > 0 {
                text_of(
                    "trn_entrants_of_max",
                    &[("count", entrant_count), ("max", tournament.max_entrants)],
                )
            } else {
                text_of("trn_entrants_count", &[("count", entrant_count)])
            },
            date: tournament
                .scheduled_at
                .filter(|_| tournament.status.is_open())
                .map(|date| day_and_time(&date, zone)),
            interested: interested.map(interested_text),
            progress: progress.map(|progress| Progress {
                label: text_of(
                    "trn_progress",
                    &[("played", progress.played), ("total", progress.total)],
                ),
                played: progress.played,
                total: progress.total,
            }),
            champion: champion.map(|name| text_with("trn_champion", &[("name", &name)])),
            title: tournament.title,
        }
    }
}
