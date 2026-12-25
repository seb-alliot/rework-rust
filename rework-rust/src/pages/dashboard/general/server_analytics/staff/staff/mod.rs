//! The three views of the staff: the team and its ranking by activity, how
//! each member moderates, and how fast the tickets are answered.
mod bot_answers;
mod ticket_desk;

use runique::prelude::*;

use bot_answers::Legacy;
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use server_analytics_frame::{
    drawing::chart_card::written_number,
    overview::{Ask, read_legacy_as},
};
use ticket_desk::hours_and_minutes;
use tools::writing::translated_texts::text;

pub use ticket_desk::{TicketDesk, tickets};

/// The lines of the ranking before « see more ».
const FIRST_LINES: usize = 5;

/// From this share of sanctions with a report, a member gets a star.
const STAR_RATE: f64 = 80.0;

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
