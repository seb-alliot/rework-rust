//! The three views of the staff: the team and its ranking by activity, how
//! each member moderates, and how fast the tickets are answered.
use runique::prelude::*;

use super::{
    chart_card::{relative_delta, written_number},
    overview::{Ask, read_legacy_as},
};
use crate::guild::analytics::staff_response;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::pages::dashboard::shared::{
    measures::{Change, Figure},
    shown_members::{MemberFiles, ShownMember},
    translated_texts::{duration, percent, text, text_with},
};

/// The lines of the ranking before « see more ».
const FIRST_LINES: usize = 5;
/// From this share of sanctions with a report, a member gets a star.
const STAR_RATE: f64 = 80.0;
const DAYS: [&str; 7] = [
    "anx_day_mon",
    "anx_day_tue",
    "anx_day_wed",
    "anx_day_thu",
    "anx_day_fri",
    "anx_day_sat",
    "anx_day_sun",
];
/// A median wait this long, in seconds, gives a cell its darkest shade.
const LONGEST_WAIT: f64 = 7200.0;
/// The hours named as slow: at least this many tickets, waiting over an hour.
const SLOW_TICKETS: f64 = 2.0;
const SLOW_WAIT: f64 = 3600.0;
const MOST_SLOW_HOURS: usize = 3;

/// What the old `/analytics` says of the staff.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Legacy {
    staff: Option<Team>,
    staff_performance: Option<Vec<Performer>>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Team {
    leaderboard: Vec<Leader>,
    active_absences: Option<f64>,
    total_staff: Option<f64>,
    meetings: Option<f64>,
    avg_meeting_attendance: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Leader {
    user_id: String,
    name: Option<String>,
    grade: Option<String>,
    avatar_url: Option<String>,
    messages: f64,
    voice_minutes: f64,
    score: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Performer {
    user_id: String,
    username: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
    report_rate: f64,
    sanctions_count: Option<f64>,
    reports_count: Option<f64>,
    warns: Option<f64>,
    bans: Option<f64>,
}

/// `/analytics/insights/staff`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct TicketsAnswer {
    timezone: String,
    measured_since: bool,
    tickets: Tickets,
    staff: Vec<Handler>,
    /// By day from Monday, then by hour.
    coverage: Vec<Vec<Slot>>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Tickets {
    opened: f64,
    previous_opened: f64,
    first_response_median_sec: Option<f64>,
    previous_first_response_median_sec: Option<f64>,
    within1h: Option<f64>,
    resolution_median_sec: Option<f64>,
    previous_resolution_median_sec: Option<f64>,
    unresolved: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Handler {
    user_id: String,
    name: Option<String>,
    claimed: f64,
    closed: f64,
    first_response_median_sec: Option<f64>,
    share: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Slot {
    opened: f64,
    median_sec: Option<f64>,
}

/// What `analytics_staff_directory` of `components/analytics/staff.html` shows.
#[derive(Serialize)]
pub struct Directory {
    tiles: Vec<Tile>,
    leaders: Vec<LeaderRow>,
    first_lines: usize,
}

#[derive(Serialize)]
struct Tile {
    label: String,
    value: String,
    icon: &'static str,
}

#[derive(Serialize)]
struct LeaderRow {
    rank: usize,
    member: ShownMember,
    grade: String,
    messages: String,
    voice: String,
    score: String,
    /// What the search and the sorting of the whole list read.
    name: String,
    volume: f64,
}

/// What `analytics_staff_performance` shows.
#[derive(Serialize)]
pub struct Performance {
    rows: Vec<PerformanceRow>,
}

#[derive(Serialize)]
struct PerformanceRow {
    member: ShownMember,
    /// `@name`, under the shown name.
    handle: String,
    has_star: bool,
    /// Sanctions, reports, warnings, bans.
    counts: Vec<String>,
    rate: String,
    rate_width: f64,
}

/// What `analytics_staff_tickets` shows.
#[derive(Serialize)]
pub struct TicketDesk {
    is_measured: bool,
    figures: Vec<Figure>,
    handlers: Vec<HandlerRow>,
    coverage_desc: String,
    hours: Vec<String>,
    coverage: Vec<CoverageRow>,
    slow_hours: Option<String>,
}

#[derive(Serialize)]
struct HandlerRow {
    member: ShownMember,
    claimed: String,
    closed: String,
    first: String,
    share: String,
}

#[derive(Serialize)]
struct CoverageRow {
    day: String,
    cells: Vec<CoverageCell>,
}

#[derive(Serialize)]
struct CoverageCell {
    /// Tickets were opened then.
    has_tickets: bool,
    /// How dark, in percent; none when the wait isn't known.
    strength: Option<i64>,
    /// How visible its dot is, from 0.35 to 1.
    dot: String,
    title: String,
}

/// The team and its ranking. `None` when the bot didn't answer.
pub async fn directory(ask: &Ask<'_>, members: &MemberFiles<'_>) -> Option<Directory> {
    let legacy: Legacy = read_legacy_as(ask).await?;
    let team = legacy.staff.unwrap_or_default();
    let tile = |label: &str, value: String, icon| Tile {
        label: text(label),
        value,
        icon,
    };
    let count = |value: Option<f64>| written_number(value.unwrap_or_default());
    Some(Directory {
        tiles: vec![
            tile("d1_sa_headcount", count(team.total_staff), "users"),
            tile(
                "d1_sa_absences",
                count(team.active_absences),
                "calendar-off",
            ),
            tile("d1_sa_meetings", count(team.meetings), "users"),
            tile(
                "d1_sa_avg_attendance",
                format!("{}%", count(team.avg_meeting_attendance)),
                "check-circle",
            ),
        ],
        leaders: team
            .leaderboard
            .iter()
            .enumerate()
            .map(|(at, leader)| {
                let member = members.show(
                    &leader.user_id,
                    leader.name.as_deref(),
                    leader.avatar_url.as_deref(),
                );
                LeaderRow {
                    rank: at + 1,
                    name: member.name.to_lowercase(),
                    member,
                    grade: leader
                        .grade
                        .clone()
                        .filter(|grade| !grade.is_empty())
                        .unwrap_or_else(|| text("d1_sa_staff")),
                    messages: written_number(leader.messages),
                    voice: hours_and_minutes(leader.voice_minutes),
                    score: written_number(leader.score),
                    volume: leader.score,
                }
            })
            .collect(),
        first_lines: FIRST_LINES,
    })
}

/// How each member of the staff moderates. `None` when the bot didn't answer.
pub async fn performance(ask: &Ask<'_>, members: &MemberFiles<'_>) -> Option<Performance> {
    let legacy: Legacy = read_legacy_as(ask).await?;
    Some(Performance {
        rows: legacy
            .staff_performance
            .unwrap_or_default()
            .iter()
            .map(|performer| {
                let username = performer.username.clone().unwrap_or_default();
                let shown = performer
                    .display_name
                    .as_deref()
                    .filter(|name| !name.is_empty())
                    .unwrap_or(&username);
                PerformanceRow {
                    member: members.show(
                        &performer.user_id,
                        Some(shown),
                        performer.avatar_url.as_deref(),
                    ),
                    handle: if username.is_empty() {
                        String::new()
                    } else {
                        format!("@{username}")
                    },
                    has_star: performer.report_rate > STAR_RATE,
                    counts: [
                        performer.sanctions_count,
                        performer.reports_count,
                        performer.warns,
                        performer.bans,
                    ]
                    .into_iter()
                    .map(|count| written_number(count.unwrap_or_default()))
                    .collect(),
                    rate: format!("{}%", written_number(performer.report_rate)),
                    rate_width: performer.report_rate.clamp(0.0, 100.0),
                }
            })
            .collect(),
    })
}

/// How fast the tickets are answered. `None` when the bot didn't answer.
pub async fn tickets(ask: &Ask<'_>, members: &MemberFiles<'_>) -> Option<TicketDesk> {
    let settings = ask.settings;
    let path = format!(
        "/analytics/insights/staff?{}&tz={}",
        settings.period_query(),
        urlencoding::encode(ask.zone.name())
    );
    let answer: TicketsAnswer = read_answer(async {
        staff_response::read(
            ask.visit.engine(),
            ask.visit.member.clone(),
            query_in(&path)?,
        )
        .await
    })
    .await?;
    let tickets = &answer.tickets;
    let compare = settings.compare;
    // A delay is better lower.
    let delay_change = |now: Option<f64>, before: Option<f64>| match (now, before) {
        (Some(now), Some(before)) if compare && before != 0.0 => {
            relative_delta(now, before).map(|delta| Change::percent(delta).inverted())
        }
        _ => None,
    };
    let delay = |seconds: Option<f64>| seconds.map_or_else(|| "–".to_string(), duration);
    let days: Vec<String> = DAYS.iter().map(|day| text(day)).collect();
    let most_opened = answer
        .coverage
        .iter()
        .flatten()
        .map(|slot| slot.opened)
        .fold(1.0, f64::max);
    let mut slow: Vec<(usize, usize, f64)> = answer
        .coverage
        .iter()
        .enumerate()
        .flat_map(|(day, row)| {
            row.iter()
                .enumerate()
                .map(move |(hour, slot)| (day, hour, slot))
        })
        .filter(|(_, _, slot)| {
            slot.opened >= SLOW_TICKETS && slot.median_sec.unwrap_or_default() > SLOW_WAIT
        })
        .map(|(day, hour, slot)| (day, hour, slot.median_sec.unwrap_or_default()))
        .collect();
    slow.sort_by(|first, second| second.2.total_cmp(&first.2));
    slow.truncate(MOST_SLOW_HOURS);
    let fallback = text("an_member_fallback");
    Some(TicketDesk {
        is_measured: answer.measured_since,
        figures: vec![
            Figure::new("anx_staff_opened", written_number(tickets.opened))
                .since(tickets.opened, compare.then_some(tickets.previous_opened)),
            Figure::new("anx_staff_first", delay(tickets.first_response_median_sec))
                .hint(text("anx_staff_first_hint"))
                .changed(delay_change(
                    tickets.first_response_median_sec,
                    tickets.previous_first_response_median_sec,
                )),
            Figure::new(
                "anx_staff_within1h",
                tickets
                    .within1h
                    .map_or_else(|| "–".to_string(), |share| percent(share, 1)),
            ),
            Figure::new("anx_staff_resolution", delay(tickets.resolution_median_sec)).changed(
                delay_change(
                    tickets.resolution_median_sec,
                    tickets.previous_resolution_median_sec,
                ),
            ),
            Figure::new("anx_staff_unresolved", written_number(tickets.unresolved)),
        ],
        handlers: answer
            .staff
            .iter()
            .map(|handler| HandlerRow {
                member: members.show(
                    &handler.user_id,
                    Some(handler.name.as_deref().unwrap_or(&fallback)),
                    None,
                ),
                claimed: written_number(handler.claimed),
                closed: written_number(handler.closed),
                first: delay(handler.first_response_median_sec),
                share: percent(handler.share, 0),
            })
            .collect(),
        coverage_desc: text_with("anx_staff_coverage_desc", &[("tz", &answer.timezone)]),
        hours: (0..24)
            .map(|hour| {
                if hour % 3 == 0 {
                    hour.to_string()
                } else {
                    String::new()
                }
            })
            .collect(),
        coverage: answer
            .coverage
            .iter()
            .zip(&days)
            .map(|(row, day)| CoverageRow {
                day: day.clone(),
                cells: row
                    .iter()
                    .enumerate()
                    .map(|(hour, slot)| {
                        let has_tickets = slot.opened > 0.0;
                        CoverageCell {
                            has_tickets,
                            strength: slot.median_sec.filter(|_| has_tickets).map(|wait| {
                                (12.0 + (wait / LONGEST_WAIT).min(1.0) * 78.0).round() as i64
                            }),
                            dot: format!("{:.2}", 0.35 + slot.opened / most_opened * 0.65),
                            title: if has_tickets {
                                text_with(
                                    "anx_staff_cell",
                                    &[
                                        ("day", day.as_str()),
                                        ("hour", &hour.to_string()),
                                        ("opened", &written_number(slot.opened)),
                                        ("delay", &delay(slot.median_sec)),
                                    ],
                                )
                            } else {
                                String::new()
                            },
                        }
                    })
                    .collect(),
            })
            .collect(),
        slow_hours: (!slow.is_empty()).then(|| {
            let hours: Vec<String> = slow
                .iter()
                .map(|(day, hour, wait)| {
                    format!(
                        "{} {hour} h ({})",
                        days.get(*day).cloned().unwrap_or_default(),
                        duration(*wait)
                    )
                })
                .collect();
            text_with("anx_staff_slow_hours", &[("hours", &hours.join(", "))])
        }),
    })
}

/// `3h05`, `3h` or `45min`.
fn hours_and_minutes(minutes: f64) -> String {
    let hours = (minutes / 60.0).floor() as i64;
    let rest = (minutes % 60.0).round() as i64;
    if hours > 0 && rest > 0 {
        format!("{hours}h{rest:02}")
    } else if hours > 0 {
        format!("{hours}h")
    } else {
        format!("{rest}min")
    }
}
