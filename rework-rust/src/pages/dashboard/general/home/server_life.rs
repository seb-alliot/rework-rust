//! The blocks answered together, at `/home-widgets`: levels, tickets,
//! events, tasks of the staff… A block whose section is closed or late shows `-`.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    cards::{
        About, Card, CardLink, Curve, Empty, Line, Part, Said, Stat, first_lines, or_dash,
        short_number,
    },
    layout::Item,
};
use crate::pages::dashboard::shared::{
    local_dates::{DatedText, LocalDate, Written},
    page_links::link_to,
    translated_texts::{signed, text, text_with},
};

/// Above it a score is good, above the next one it is to watch.
const GOOD_SCORE: i64 = 70;
const FAIR_SCORE: i64 = 40;
/// In milliseconds: under the first the bot is quick, under the second it is slow.
const QUICK_ANSWER: i64 = 200;
const SLOW_ANSWER: i64 = 500;
const GIGABYTE: f64 = 1024.0;

/// The blocks of this kind, and the name of their section.
const SECTIONS: [(&str, &str); 14] = [
    ("leveling", "leveling"),
    ("invites", "invites"),
    ("economy", "economy"),
    ("tickets", "tickets"),
    ("events", "events"),
    ("polls", "polls"),
    ("serverInfo", "serverInfo"),
    ("quickGuide", "quickGuide"),
    ("botHosting", "hosting"),
    ("pulse", "pulse"),
    ("shield", "shield"),
    ("myTasks", "myTasks"),
    ("boosts", "boosts"),
    ("climate", "climate"),
];

/// Where to ask for what `items` show; `None` when none of them is of this kind.
pub fn path_for(items: &[Item]) -> Option<String> {
    let sections: Vec<&str> = SECTIONS
        .iter()
        .filter(|(id, _)| items.iter().any(|item| item.id == *id))
        .map(|(_, section)| *section)
        .collect();
    (!sections.is_empty()).then(|| format!("/home-widgets?sections={}", sections.join(",")))
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Sections {
    leveling: Option<Leveling>,
    invites: Option<Invites>,
    economy: Option<Economy>,
    tickets: Option<Tickets>,
    events: Option<Events>,
    polls: Option<Polls>,
    server_info: Option<ServerInfo>,
    quick_guide: Option<QuickGuide>,
    hosting: Option<Hosting>,
    pulse: Option<Pulse>,
    shield: Option<Shield>,
    my_tasks: Option<MyTasks>,
    boosts: Option<Boosts>,
    climate: Option<Climate>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Leveling {
    enabled: bool,
    ranked_members: i64,
    average_level: Option<f64>,
    active_members: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Invites {
    active_codes: i64,
    joined_recently: i64,
    retention_percent: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Economy {
    enabled: bool,
    total_balance: f64,
    players: i64,
    active_players: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tickets {
    open: i64,
    claimed: i64,
    closed_recently: i64,
}

#[derive(Deserialize)]
struct Events {
    upcoming: Vec<Event>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    title: String,
    #[serde(rename = "type")]
    kind: String,
    status: String,
    starts_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
struct Polls {
    open: Vec<Poll>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Poll {
    title: String,
    closes_at: Option<DateTime<Utc>>,
    vote_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerInfo {
    name: Option<String>,
    member_count: Option<i64>,
    boost_level: Option<i64>,
    boost_count: Option<i64>,
    owner_tag: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct QuickGuide {
    bot_invited: bool,
    logs_configured: bool,
    tickets_configured: bool,
    staff_roles_configured: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Hosting {
    cpu_percent: Option<f64>,
    memory_used_mb: f64,
    memory_total_mb: f64,
    latency_ms: i64,
    uptime_seconds: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pulse {
    has_data: bool,
    score: Option<i64>,
    trend_delta: f64,
    alert_count: i64,
    history: Vec<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shield {
    configured: bool,
    jailed: i64,
    jailed_recently: i64,
    open_waves: i64,
    pending_vision: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MyTasks {
    is_staff: bool,
    open: i64,
    overdue: i64,
    next: Vec<Task>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Task {
    title: String,
    due_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Boosts {
    has_data: bool,
    tier: Option<i64>,
    boost_count: Option<i64>,
    booster_count: Option<i64>,
    delta: Option<i64>,
    lost_recently: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Climate {
    enabled: bool,
    analyzed: i64,
    toxic_percent: Option<f64>,
    dominant_emotion: Option<String>,
    history: Vec<f64>,
}

/// What a block says besides its section.
pub struct Around<'a> {
    pub guild_id: &'a str,
    pub guild_name: &'a str,
    /// Counted by the statistics, when they were asked for.
    pub members: Option<i64>,
    pub zone: &'a Tz,
}

/// `35%`, without needless decimals.
fn share(value: Option<f64>) -> String {
    or_dash(value.map(|value| format!("{value}%")))
}

fn count(value: Option<i64>) -> String {
    or_dash(value.map(short_number))
}

fn said(name: &str, count: i64) -> String {
    text_with(name, &[("n", &count.to_string())])
}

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
        1440.. => said("home_uptime_days", minutes / 1440),
        60.. => said("home_uptime_hours", minutes / 60),
        _ => said("home_uptime_minutes", minutes.max(1)),
    }
}

impl Around<'_> {
    fn link(&self, path: &str, name: &str) -> Option<CardLink> {
        CardLink::to(self.guild_id, path, name)
    }

    fn moment(&self, date: &DateTime<Utc>) -> LocalDate {
        LocalDate::of(date, Written::Moment, self.zone)
    }
}

impl Sections {
    /// `None` for a block of another kind.
    pub fn card(&self, item: &Item, around: &Around<'_>) -> Option<Card> {
        Some(match item.id {
            "leveling" => self.leveling(around),
            "invites" => self.invites(around),
            "economy" => self.economy(around),
            "tickets" => self.tickets(around),
            "events" => self.events(item, around),
            "polls" => self.polls(item, around),
            "serverInfo" => self.server_info(around),
            "quickGuide" => self.quick_guide(around),
            "botHosting" => self.hosting(),
            "pulse" => self.pulse(around),
            "shield" => self.shield(around),
            "myTasks" => self.my_tasks(item, around),
            "boosts" => self.boosts(around),
            "climate" => self.climate(around),
            _ => return None,
        })
    }

    fn leveling(&self, around: &Around<'_>) -> Card {
        let leveling = self.leveling.as_ref();
        let average = leveling.and_then(|leveling| leveling.average_level);
        Card {
            link: around.link("/leveling", "home_leaderboard"),
            figures: vec![
                Stat::new(
                    "home_avg_level",
                    or_dash(average.map(|level| level.to_string())),
                ),
                Stat::new(
                    "home_active_7d",
                    count(leveling.map(|leveling| leveling.active_members)),
                ),
            ],
            notes: vec![Said::new(
                match leveling {
                    None => text("home_leveling_hint"),
                    Some(leveling) if !leveling.enabled => text("home_leveling_disabled"),
                    Some(leveling) => said("home_leveling_ranked", leveling.ranked_members),
                },
                "",
            )],
            ..Card::default()
        }
    }

    fn invites(&self, around: &Around<'_>) -> Card {
        let invites = self.invites.as_ref();
        Card {
            link: around.link("/invitations", "home_details"),
            figures: vec![
                Stat::new(
                    "home_active_invites",
                    count(invites.map(|invites| invites.active_codes)),
                ),
                Stat::new(
                    "home_retention",
                    share(invites.and_then(|invites| invites.retention_percent)),
                )
                .toned("success"),
            ],
            notes: vec![Said::new(
                invites.map_or_else(
                    || text("home_invites_hint"),
                    |invites| said("home_invites_joined", invites.joined_recently),
                ),
                "",
            )],
            ..Card::default()
        }
    }

    fn economy(&self, around: &Around<'_>) -> Card {
        let economy = self.economy.as_ref();
        Card {
            link: around.link("/economy", "home_manage"),
            figures: vec![
                Stat::new(
                    "home_in_circulation",
                    count(economy.map(|economy| economy.total_balance.round() as i64)),
                ),
                Stat::new(
                    "home_active_7d",
                    count(economy.map(|economy| economy.active_players)),
                ),
            ],
            notes: vec![Said::new(
                match economy {
                    None => text("home_economy_hint"),
                    Some(economy) if !economy.enabled => text("home_economy_disabled"),
                    Some(economy) => said("home_economy_players", economy.players),
                },
                "",
            )],
            ..Card::default()
        }
    }

    fn tickets(&self, around: &Around<'_>) -> Card {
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

    fn events(&self, item: &Item, around: &Around<'_>) -> Card {
        let events = self.events.as_ref();
        let upcoming = events
            .map(|events| events.upcoming.as_slice())
            .unwrap_or_default();
        let lines = upcoming.iter().map(|event| {
            let is_ongoing = event.status == "ONGOING";
            Line {
                href: Some(link_to(around.guild_id, "/events")),
                title: event.title.clone(),
                detail: event.starts_at.is_none().then(|| event.kind.clone()),
                date: event
                    .starts_at
                    .as_ref()
                    .map(|date| DatedText::alone(around.moment(date))),
                badge: Some(if is_ongoing {
                    Said::new(text("ev_status_ongoing"), "success")
                } else {
                    Said::new(text("ev_status_published"), "neutral")
                }),
                ..Line::default()
            }
        });
        let lines = first_lines(lines, if item.row_span >= 2 { 5 } else { 3 }, 3);
        Card {
            link: around.link("/events", "home_see_everything"),
            empty: if lines.is_empty() {
                Empty::new(
                    "home_no_upcoming_events",
                    Some("home_create_event_hint"),
                    "",
                )
            } else {
                None
            },
            parts: listed(lines),
            ..Card::default()
        }
    }

    fn polls(&self, item: &Item, around: &Around<'_>) -> Card {
        let polls = self.polls.as_ref();
        let open = polls.map(|polls| polls.open.as_slice()).unwrap_or_default();
        let lines = open.iter().map(|poll| Line {
            title: poll.title.clone(),
            detail: Some(said("home_poll_votes", poll.vote_count)),
            date: poll
                .closes_at
                .as_ref()
                .map(|date| DatedText::of("home_poll_closes", around.moment(date))),
            ..Line::default()
        });
        let lines = first_lines(lines, if item.row_span >= 2 { 5 } else { 3 }, 3);
        Card {
            link: around.link("/staff-management/polls", "home_see_everything"),
            empty: if lines.is_empty() {
                Empty::new("home_no_active_polls", Some("home_polls_hint"), "")
            } else {
                None
            },
            parts: listed(lines),
            ..Card::default()
        }
    }

    fn server_info(&self, around: &Around<'_>) -> Card {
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
                            format!("{} · {boosts}", said("home_boost_level", level))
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

    fn quick_guide(&self, around: &Around<'_>) -> Card {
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

    fn hosting(&self) -> Card {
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

    fn pulse(&self, around: &Around<'_>) -> Card {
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
                Said::new(said("home_pulse_alerts", alerts), "warning")
            } else {
                Said::new(text("home_pulse_no_alert"), "")
            }],
            ..card
        }
    }

    fn shield(&self, around: &Around<'_>) -> Card {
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

    fn my_tasks(&self, item: &Item, around: &Around<'_>) -> Card {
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

    fn boosts(&self, around: &Around<'_>) -> Card {
        let boosts = self.boosts.as_ref();
        let card = Card {
            link: around.link("/analytics", "home_details"),
            ..Card::default()
        };
        if boosts.is_some_and(|boosts| !boosts.has_data) {
            return Card {
                notes: vec![Said::new(text("home_boosts_no_data"), "")],
                ..card
            };
        }
        let tier = boosts.and_then(|boosts| boosts.tier);
        let delta = boosts.and_then(|boosts| boosts.delta).unwrap_or_default();
        let counts = [
            ("home_boosts_count", boosts.and_then(|b| b.boost_count)),
            ("home_boosts_boosters", boosts.and_then(|b| b.booster_count)),
        ];
        let counts: Vec<String> = counts
            .into_iter()
            .filter_map(|(name, count)| Some(said(name, count?)))
            .collect();
        let mut notes = vec![Said::new(
            or_dash((!counts.is_empty()).then(|| counts.join(" · "))),
            "strong",
        )];
        notes.extend(boosts.map(|boosts| match boosts.lost_recently {
            0 => Said::new(text("home_boosts_none_lost"), ""),
            lost => Said::new(said("home_boosts_lost", lost), "warning"),
        }));
        Card {
            figures: vec![Stat {
                value: or_dash(tier.map(|tier| said("home_boosts_level", tier))),
                change: moved(delta, format!(" · {}", text("home_boosts_delta"))),
                ..Stat::default()
            }],
            notes,
            ..card
        }
    }

    fn climate(&self, around: &Around<'_>) -> Card {
        let climate = self.climate.as_ref();
        let card = Card {
            link: around.link("/analytics", "home_details"),
            curve: climate.and_then(|climate| Curve::of(&climate.history, "var(--series-2)")),
            ..Card::default()
        };
        if climate.is_some_and(|climate| !climate.enabled && climate.analyzed == 0) {
            return Card {
                notes: vec![Said::new(text("home_climate_disabled"), "")],
                ..card
            };
        }
        Card {
            figures: vec![Stat::new(
                "home_climate_toxic",
                share(climate.and_then(|climate| climate.toxic_percent)),
            )],
            notes: climate
                .map(|climate| {
                    let emotion = match climate.dominant_emotion.as_deref() {
                        Some("joy") => text("home_climate_emotion_joy"),
                        Some("sad") => text("home_climate_emotion_sad"),
                        Some("anger") => text("home_climate_emotion_anger"),
                        Some("fear") => text("home_climate_emotion_fear"),
                        _ => or_dash(None),
                    };
                    let analyzed = said("home_climate_analyzed", climate.analyzed);
                    let title = text("home_climate_emotion");
                    Said::new(format!("{title} : {emotion} · {analyzed}"), "")
                })
                .into_iter()
                .collect(),
            ..card
        }
    }
}

/// `+3`, then `after`; nothing when it didn't move.
fn moved(delta: i64, after: String) -> Option<Said> {
    let tone = if delta > 0 { "success" } else { "danger" };
    (delta != 0).then(|| Said::new(format!("{}{after}", signed(delta)), tone))
}

/// Lines without a title of their own.
fn listed(lines: Vec<Line>) -> Vec<Part> {
    if lines.is_empty() {
        return Vec::new();
    }
    vec![Part { title: None, lines }]
}

/// Kotbo's last changes, from its public changelog.
#[derive(Deserialize)]
pub struct Changelog {
    #[serde(default)]
    commits: Vec<Commit>,
}

#[derive(Deserialize)]
struct Commit {
    #[serde(rename = "type")]
    kind: String,
    scope: Option<String>,
    title: String,
    description: Option<String>,
    date: Option<DateTime<Utc>>,
}

pub fn news(changelog: Option<&Changelog>, item: &Item, zone: &Tz) -> Card {
    let commits = changelog
        .map(|changelog| changelog.commits.as_slice())
        .unwrap_or_default();
    let lines = commits.iter().map(|commit| {
        let (name, tone) = match commit.kind.as_str() {
            "feat" => (text("home_type_feat"), "success"),
            "fix" => (text("home_type_fix"), "warning"),
            "refactor" => (text("home_type_refactor"), "primary"),
            "perf" => ("Perf".to_string(), "primary"),
            "test" => ("Test".to_string(), "neutral"),
            other => (other.to_string(), "neutral"),
        };
        let scope = commit.scope.as_deref().filter(|scope| !scope.is_empty());
        Line {
            about: Some(About {
                label: match scope {
                    Some(scope) => format!("{name} ({scope})"),
                    None => name,
                },
                tone: Some(tone),
                when: commit
                    .date
                    .as_ref()
                    .map(|date| long_ago(date, zone))
                    .unwrap_or_default(),
            }),
            title: commit.title.clone(),
            detail: commit.description.clone().filter(|said| !said.is_empty()),
            ..Line::default()
        }
    });
    let lines = first_lines(lines, if item.row_span >= 2 { 6 } else { 3 }, 3);
    Card {
        empty: if lines.is_empty() {
            Empty::new("home_no_updates", None, "")
        } else {
            None
        },
        parts: listed(lines),
        ..Card::default()
    }
}

/// `il y a 5min`, `Hier`, then the day after a month.
fn long_ago(date: &DateTime<Utc>, zone: &Tz) -> String {
    let minutes = (Utc::now() - date).num_minutes();
    match minutes {
        ..1 => text("home_rel_now"),
        1..60 => said("home_rel_min", minutes),
        60..1440 => said("home_rel_hours", minutes / 60),
        1440..2880 => text("home_rel_yesterday"),
        2880..43_200 => said("home_rel_days", minutes / 1440),
        _ => LocalDate::of(date, Written::ShortDay, zone).written(),
    }
}
