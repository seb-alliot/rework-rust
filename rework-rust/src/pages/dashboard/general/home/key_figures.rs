//! The server's figures on the home page, and its health.
use runique::prelude::*;

use crate::pages::dashboard::shared::{
    page_links::link_to,
    translated_texts::{counted, number, signed, text, text_with},
};

/// Above it a score is good, above the next one it is to watch.
const GOOD_SCORE: i64 = 70;
const FAIR_SCORE: i64 = 40;

/// `/analytics`, of which the home page reads the figures of the moment.
#[derive(Deserialize)]
pub struct Analytics {
    live: Live,
    totals: Moves,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Live {
    humans_count: i64,
    bots_count: i64,
    online_members: i64,
    idle_members: i64,
    dnd_members: i64,
    voice_connected: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Moves {
    joins: i64,
    leaves: i64,
    net_growth: i64,
}

#[derive(Serialize)]
pub struct Figure {
    label: String,
    icon: &'static str,
    value: String,
    note: String,
    falls: bool,
    /// The page it opens, when the member may see it.
    href: Option<String>,
}

/// `members_page`: where the number of members leads.
pub fn figures(analytics: &Analytics, members_page: Option<String>) -> Vec<Figure> {
    let Analytics { live, totals } = analytics;
    let figure = |label, icon, value, note| Figure {
        label: text(label),
        icon,
        value,
        note,
        falls: false,
        href: None,
    };
    let connected = live.online_members + live.idle_members + live.dnd_members;
    vec![
        Figure {
            href: members_page,
            ..figure(
                "home_members_label",
                "user",
                number(live.humans_count),
                counted(live.bots_count, "home_bots_one", "home_bots_count"),
            )
        },
        figure(
            "home_connected_label",
            "wifi",
            number(connected),
            text_with(
                "home_online_available",
                &[("n", &number(live.online_members))],
            ),
        ),
        figure(
            "home_in_voice",
            "mic",
            number(live.voice_connected),
            text("home_right_now"),
        ),
        Figure {
            falls: totals.net_growth < 0,
            ..figure(
                "home_this_week",
                "trending-up",
                signed(totals.net_growth),
                text_with(
                    "home_joins_leaves_note",
                    &[
                        ("joins", &number(totals.joins)),
                        ("leaves", &number(totals.leaves)),
                    ],
                ),
            )
        },
    ]
}

/// `/home-widgets?sections=pulse`; empty when the section is closed.
#[derive(Deserialize)]
pub struct Widgets {
    pulse: Option<Pulse>,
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

#[derive(Serialize)]
pub struct Health {
    /// `None` before the first full day.
    score: Option<i64>,
    /// As a `badge`.
    tone: &'static str,
    change: Option<String>,
    rises: bool,
    note: String,
    has_alerts: bool,
    /// The last scores, as an SVG `polyline` reads them.
    points: Option<String>,
    href: String,
}

impl Health {
    pub fn of(widgets: Widgets, guild_id: &str) -> Option<Self> {
        let pulse = widgets.pulse?;
        let score = pulse.score.filter(|_| pulse.has_data);
        let delta = pulse.trend_delta.round() as i64;
        Some(Self {
            score,
            tone: match score {
                Some(GOOD_SCORE..) => "success",
                Some(FAIR_SCORE..) => "warning",
                Some(_) => "danger",
                None => "neutral",
            },
            change: (score.is_some() && delta != 0).then(|| signed(delta)),
            rises: delta > 0,
            has_alerts: pulse.alert_count > 0,
            note: match (score, pulse.alert_count) {
                (None, _) => text("home_pulse_no_data"),
                (_, 0) => text("home_pulse_no_alert"),
                (_, alerts) => text_with("home_pulse_alerts", &[("n", &alerts.to_string())]),
            },
            points: (pulse.history.len() > 1).then(|| curve(&pulse.history)),
            href: link_to(guild_id, "/pulse"),
        })
    }
}

/// `history` in a square of 100, stretched by the page.
fn curve(history: &[f64]) -> String {
    let highest = history.iter().copied().fold(f64::MIN, f64::max);
    let lowest = history.iter().copied().fold(f64::MAX, f64::min);
    let span = if highest > lowest {
        highest - lowest
    } else {
        1.0
    };
    let step = 100.0 / (history.len() - 1) as f64;
    history
        .iter()
        .enumerate()
        .map(|(at, score)| {
            let y = 90.0 - (score - lowest) / span * 80.0;
            format!("{:.1},{y:.1}", at as f64 * step)
        })
        .collect::<Vec<_>>()
        .join(" ")
}
