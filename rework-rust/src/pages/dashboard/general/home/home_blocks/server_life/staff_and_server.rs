//! The blocks about the staff and the server: tickets, tasks, protection, hosting.
use runique::prelude::*;

use super::{
    Around,
    community::{FAIR_SCORE, GOOD_SCORE, moved},
    count, listed,
    sections::{QuickGuide, Sections},
    share, text_with_count,
};
use crate::{
    cards::{Card, Curve, Line, Said, Stat, first_lines, or_dash},
    layout::Item,
};
use pages_core::dashboard::shared::{
    page::page_links::link_to,
    writing::{local_dates::DatedText, translated_texts::text},
};

/// In milliseconds: under the first the bot is quick, under the second it is slow.
const QUICK_ANSWER: i64 = 200;

const SLOW_ANSWER: i64 = 500;

const GIGABYTE: f64 = 1024.0;

/// `512 MB`, `1.5 GB`.
fn memory(megabytes: f64) -> String {
    if megabytes >= GIGABYTE {
        format!("{:.1} GB", megabytes / GIGABYTE)
    } else {
        format!("{megabytes} MB")
    }
}

fn uptime(seconds: f64) -> String {
    let minutes = (seconds / 60.0) as i64;
    match minutes {
        1440.. => text_with_count("home_uptime_days", minutes / 1440),
        60.. => text_with_count("home_uptime_hours", minutes / 60),
        _ => text_with_count("home_uptime_minutes", minutes.max(1)),
    }
}

impl Sections {
    pub(super) fn tickets(&self, around: &Around<'_>) -> Card {
        let tickets = self.tickets.as_ref();
        Card {
            link: around.link("/tickets", "home_see_everything"),
            figures: vec![
                Stat::new(
                    "home_open_tickets",
                    count(tickets.map(|tickets| tickets.open)),
                ),
                Stat::new(
                    "home_in_progress",
                    count(tickets.map(|tickets| tickets.claimed)),
                )
                .toned("warning"),
                Stat::new(
                    "home_closed_7d",
                    count(tickets.map(|tickets| tickets.closed_recently)),
                )
                .toned("success"),
            ],
            ..Card::default()
        }
    }

    pub(super) fn server_info(&self, around: &Around<'_>) -> Card {
        let info = self.server_info.as_ref();
        let named = |name: Option<&String>| name.filter(|name| !name.is_empty()).cloned();
        let members = info.and_then(|info| info.member_count).or(around.members);
        let level = info.and_then(|info| info.boost_level);
        Card {
            facts: vec![
                Stat::new(
                    "home_name_label",
                    named(info.and_then(|info| info.name.as_ref()))
                        .unwrap_or_else(|| around.guild_name.to_string()),
                ),
                Stat::new("home_members_label", count(members)),
                Stat {
                    icon: if level.is_some() { "star" } else { "" },
                    ..Stat::new(
                        "home_mod_boosts_title",
                        or_dash(level.map(|level| {
                            let boosts = info.and_then(|info| info.boost_count);
                            let boosts = boosts.unwrap_or_default();
                            format!("{} · {boosts}", text_with_count("home_boost_level", level))
                        })),
                    )
                },
                Stat::new(
                    "home_owner",
                    or_dash(named(info.and_then(|info| info.owner_tag.as_ref()))),
                ),
            ],
            ..Card::default()
        }
    }

    pub(super) fn quick_guide(&self, around: &Around<'_>) -> Card {
        let guide = self.quick_guide.as_ref();
        let step = |name: &str, path: &str, is_done: fn(&QuickGuide) -> bool| Line {
            title: text(name),
            is_done: Some(guide.is_some_and(is_done)),
            href: guide.is_some().then(|| link_to(around.guild_id, path)),
            ..Line::default()
        };
        Card {
            parts: listed(vec![
                step("home_guide_invite", "/modules", |guide| guide.bot_invited),
                step("home_guide_logs", "/logs", |guide| guide.logs_configured),
                step("home_guide_tickets", "/tickets", |guide| {
                    guide.tickets_configured
                }),
                step("home_guide_roles", "/staff-management/roles", |guide| {
                    guide.staff_roles_configured
                }),
            ]),
            ..Card::default()
        }
    }

    pub(super) fn hosting(&self) -> Card {
        let hosting = self.hosting.as_ref();
        let cpu = hosting.and_then(|hosting| hosting.cpu_percent);
        let filled = hosting
            .filter(|hosting| hosting.memory_total_mb > 0.0)
            .map(|hosting| hosting.memory_used_mb / hosting.memory_total_mb * 100.0);
        Card {
            state: hosting.map(|_| text("home_online_label")),
            facts: vec![
                Stat {
                    fill: Some(cpu.unwrap_or_default().clamp(0.0, 100.0)),
                    ..Stat::new("home_cpu", share(cpu))
                },
                Stat {
                    fill: Some(filled.unwrap_or_default().round().min(100.0)),
                    ..Stat::new(
                        "home_ram",
                        or_dash(hosting.map(|hosting| {
                            let (used, total) = (hosting.memory_used_mb, hosting.memory_total_mb);
                            format!("{} / {}", memory(used), memory(total))
                        })),
                    )
                },
                Stat::new(
                    "home_api_latency",
                    or_dash(hosting.map(|hosting| format!("{} ms", hosting.latency_ms))),
                )
                .toned(match hosting.map(|hosting| hosting.latency_ms) {
                    None => "",
                    Some(..QUICK_ANSWER) => "success",
                    Some(..SLOW_ANSWER) => "warning",
                    Some(_) => "danger",
                }),
                Stat::new(
                    "home_uptime",
                    or_dash(hosting.map(|hosting| uptime(hosting.uptime_seconds))),
                ),
            ],
            ..Card::default()
        }
    }

    pub(super) fn pulse(&self, around: &Around<'_>) -> Card {
        let card = Card {
            link: around.link("/pulse", "home_pulse_open"),
            curve: self
                .pulse
                .as_ref()
                .and_then(|pulse| Curve::of(&pulse.history, "var(--primary-color)")),
            ..Card::default()
        };
        if self.pulse.as_ref().is_some_and(|pulse| !pulse.has_data) {
            return Card {
                notes: vec![Said::new(text("home_pulse_no_data"), "")],
                ..card
            };
        }
        let score = self.pulse.as_ref().and_then(|pulse| pulse.score);
        let delta = self
            .pulse
            .as_ref()
            .map_or(0, |pulse| pulse.trend_delta.round() as i64);
        let alerts = self.pulse.as_ref().map_or(0, |pulse| pulse.alert_count);
        Card {
            figures: vec![Stat {
                value: or_dash(score.map(|score| score.to_string())),
                unit: "/100",
                tone: match score {
                    Some(GOOD_SCORE..) => "success",
                    Some(FAIR_SCORE..) => "warning",
                    Some(_) => "danger",
                    None => "",
                },
                change: moved(delta, String::new()),
                ..Stat::default()
            }],
            notes: vec![if alerts > 0 {
                Said::new(text_with_count("home_pulse_alerts", alerts), "warning")
            } else {
                Said::new(text("home_pulse_no_alert"), "")
            }],
            ..card
        }
    }

    pub(super) fn shield(&self, around: &Around<'_>) -> Card {
        let shield = self.shield.as_ref();
        let mut notes = Vec::new();
        if let Some(shield) = shield {
            for (name, waiting) in [
                ("home_shield_waves", shield.open_waves),
                ("home_shield_vision", shield.pending_vision),
            ] {
                if waiting > 0 {
                    notes.push(Said::new(format!("{} : {waiting}", text(name)), "warning"));
                }
            }
            if notes.is_empty() {
                let calm = if shield.configured {
                    "home_shield_calm"
                } else {
                    "home_shield_not_configured"
                };
                notes.push(Said::new(text(calm), ""));
            }
        }
        Card {
            link: around.link("/security/anti-raid", "home_details"),
            figures: vec![
                Stat::new(
                    "home_shield_jailed",
                    count(shield.map(|shield| shield.jailed)),
                ),
                Stat::new(
                    "home_shield_jailed_7d",
                    count(shield.map(|shield| shield.jailed_recently)),
                ),
            ],
            notes,
            ..Card::default()
        }
    }

    pub(super) fn my_tasks(&self, item: &Item, around: &Around<'_>) -> Card {
        let tasks = self.my_tasks.as_ref();
        let card = Card {
            link: around.link("/doing-lists", "home_see_everything"),
            ..Card::default()
        };
        let nothing = match tasks {
            Some(tasks) if !tasks.is_staff => Some("home_tasks_not_staff"),
            Some(tasks) if tasks.open == 0 => Some("home_tasks_none"),
            _ => None,
        };
        if let Some(nothing) = nothing {
            return Card {
                notes: vec![Said::new(text(nothing), "")],
                ..card
            };
        }
        let now = Utc::now();
        let next = tasks.map(|tasks| tasks.next.as_slice()).unwrap_or_default();
        let lines = next.iter().map(|task| Line {
            title: task.title.clone(),
            is_late: task.due_at.is_some_and(|due| due < now),
            date: task
                .due_at
                .as_ref()
                .map(|due| DatedText::of("home_tasks_due", around.moment(due))),
            ..Line::default()
        });
        Card {
            figures: vec![
                Stat::new("home_tasks_open", count(tasks.map(|tasks| tasks.open))),
                Stat::new(
                    "home_tasks_overdue",
                    count(tasks.map(|tasks| tasks.overdue)),
                )
                .toned(match tasks {
                    Some(tasks) if tasks.overdue > 0 => "danger",
                    _ => "success",
                }),
            ],
            parts: listed(first_lines(
                lines,
                if item.row_span >= 2 { 3 } else { 2 },
                2,
            )),
            ..card
        }
    }
}
