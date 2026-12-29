//! How fast the tickets are answered, and when nobody is there.
use runique::prelude::*;

use super::bot_answers::{Slot, Tickets, TicketsAnswer};
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use guild_analytics::team::staff_response;
use server_analytics_frame::{
    drawing::chart_card::{relative_delta, written_number},
    overview::Ask,
};
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::measures::{Change, Figure},
    writing::translated_texts::{duration, percent, text, text_with},
};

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

/// How fast the tickets are answered. `None` when it couldn't be read.
pub async fn tickets(ask: &Ask<'_>, members: &MemberFiles<'_>) -> Option<TicketDesk> {
    let settings = ask.settings;
    let path = format!(
        "/analytics/insights/staff?{}&tz={}",
        settings.period_query(),
        runique::urlencoding::encode(ask.zone.name())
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
    let days = DAYS.map(text);
    let most_opened = answer
        .coverage
        .iter()
        .flatten()
        .map(|slot| slot.opened)
        .fold(1.0, f64::max);
    let fallback = text("an_member_fallback");
    Some(TicketDesk {
        is_measured: answer.measured_since,
        figures: figures(&answer.tickets, settings.compare),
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
        slow_hours: slow_hours(&answer.coverage, &days),
        coverage: answer
            .coverage
            .iter()
            .zip(days)
            .map(|(row, day)| CoverageRow {
                cells: row
                    .iter()
                    .enumerate()
                    .map(|(hour, slot)| coverage_cell(slot, &day, hour, most_opened))
                    .collect(),
                day,
            })
            .collect(),
    })
}

fn delay(seconds: Option<f64>) -> String {
    seconds.map_or_else(|| "–".to_string(), duration)
}

fn figures(tickets: &Tickets, compare: bool) -> Vec<Figure> {
    // A delay is better lower.
    let delay_change = |now: Option<f64>, before: Option<f64>| match (now, before) {
        (Some(now), Some(before)) if compare && before != 0.0 => {
            relative_delta(now, before).map(|delta| Change::percent(delta).inverted())
        }
        _ => None,
    };
    vec![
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
    ]
}

fn coverage_cell(slot: &Slot, day: &str, hour: usize, most_opened: f64) -> CoverageCell {
    let has_tickets = slot.opened > 0.0;
    let title = if has_tickets {
        text_with(
            "anx_staff_cell",
            &[
                ("day", day),
                ("hour", &hour.to_string()),
                ("opened", &written_number(slot.opened)),
                ("delay", &delay(slot.median_sec)),
            ],
        )
    } else {
        String::new()
    };
    CoverageCell {
        has_tickets,
        strength: slot
            .median_sec
            .filter(|_| has_tickets)
            .map(|wait| (12.0 + (wait / LONGEST_WAIT).min(1.0) * 78.0).round() as i64),
        dot: format!("{:.2}", 0.35 + slot.opened / most_opened * 0.65),
        title,
    }
}

/// The hours where members wait the longest, in one sentence.
fn slow_hours(coverage: &[Vec<Slot>], days: &[String]) -> Option<String> {
    let mut slow: Vec<(usize, usize, f64)> = Vec::new();
    for (day, row) in coverage.iter().enumerate() {
        for (hour, slot) in row.iter().enumerate() {
            let wait = slot.median_sec.unwrap_or_default();
            if slot.opened >= SLOW_TICKETS && wait > SLOW_WAIT {
                slow.push((day, hour, wait));
            }
        }
    }
    if slow.is_empty() {
        return None;
    }
    slow.sort_by(|first, second| second.2.total_cmp(&first.2));
    slow.truncate(MOST_SLOW_HOURS);
    let hours: Vec<String> = slow
        .iter()
        .map(|(day, hour, wait)| {
            let day = days.get(*day).map(String::as_str).unwrap_or_default();
            format!("{day} {hour} h ({})", duration(*wait))
        })
        .collect();
    Some(text_with(
        "anx_staff_slow_hours",
        &[("hours", &hours.join(", "))],
    ))
}

/// `3h05`, `3h` or `45min`.
pub(super) fn hours_and_minutes(minutes: f64) -> String {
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
