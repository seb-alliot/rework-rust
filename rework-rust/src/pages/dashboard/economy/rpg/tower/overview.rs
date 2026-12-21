//! How the climbs go: who plays, how far, and what kills.
use runique::prelude::*;

use super::{
    Tower,
    leaderboards::{self, Line},
    navigation::Section,
};
use crate::pages::dashboard::{
    economy::rpg::Known,
    shared::translated_texts::{decimal, number, percent, text, text_with},
};

const FIRST: usize = 5;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    players: i64,
    runs: i64,
    active_runs: i64,
    best_floor: i64,
}

/// What the climbs that ended say.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Insights {
    finished_runs: i64,
    average_floor: f64,
    /// Out of 100.
    death_rate: f64,
    /// The worst first.
    top_killers: Vec<Killer>,
    deadliest_floor: Option<Deadliest>,
    /// One for each drawn floor.
    #[serde(default)]
    cards: Vec<Card>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Killer {
    name: String,
    deaths: i64,
}

#[derive(Deserialize)]
struct Deadliest {
    floor: i64,
    label: Option<String>,
    #[serde(default)]
    name: String,
    deaths: i64,
}

#[derive(Deserialize)]
struct Card {
    floor: i64,
    /// `A`, `B`… when the floor has several.
    #[serde(default)]
    variant: String,
    #[serde(default)]
    chance: f64,
    #[serde(default)]
    name: String,
    arrivals: i64,
    cleared: i64,
    deaths: i64,
    #[serde(default)]
    left: i64,
}

#[derive(Serialize)]
pub struct Overview {
    figures: Vec<Tile>,
    alerts: Vec<Alert>,
    first: Vec<Line>,
    board: String,
    killers: Vec<Killer>,
    /// Empty while no one reached a drawn floor.
    cards: Vec<CardLine>,
}

/// As `rpg_tower_tiles` of `components/rpg/tower/shared.html` takes it.
#[derive(Serialize)]
pub struct Tile {
    pub label: String,
    pub value: String,
    pub note: String,
    pub icon: &'static str,
    pub hint: String,
}

#[derive(Serialize)]
struct Alert {
    level: &'static str,
    text: String,
    /// Where to act, if there is something to do.
    action: Option<Action>,
}

#[derive(Serialize)]
struct Action {
    label: String,
    href: String,
}

#[derive(Serialize)]
struct CardLine {
    floor: String,
    name: String,
    arrivals: String,
    cleared: String,
    deaths: String,
    left: String,
    /// Out of 100.
    rate: i64,
    rate_label: String,
}

impl Tile {
    pub fn of(label: &str, value: String, icon: &'static str) -> Self {
        Self {
            label: text(label),
            value,
            note: String::new(),
            icon,
            hint: String::new(),
        }
    }

    pub fn noted(self, note: String) -> Self {
        Self { note, ..self }
    }

    fn hinted(self, hint: &str) -> Self {
        Self {
            hint: text(hint),
            ..self
        }
    }
}

impl Overview {
    pub fn of(tower: &Tower, known: &Known) -> Self {
        let insights = &tower.insights;
        let has_cards = insights.cards.iter().any(|card| card.arrivals > 0);
        Self {
            figures: figures(&tower.stats, insights),
            alerts: alerts(tower, known.address),
            first: leaderboards::season(tower, FIRST, false, known),
            board: Section::Board.at(known.address, false),
            killers: insights.top_killers.clone(),
            cards: if has_cards {
                insights.cards.iter().map(Card::line).collect()
            } else {
                Vec::new()
            },
        }
    }
}

fn figures(stats: &Stats, insights: &Insights) -> Vec<Tile> {
    let once_ended = |value: String| {
        if insights.finished_runs > 0 {
            value
        } else {
            "–".to_owned()
        }
    };
    vec![
        Tile::of("eco_tower_stat_players", number(stats.players), "users")
            .noted(text_with(
                "eco_tower_kpi_active",
                &[("count", &number(stats.active_runs))],
            ))
            .hinted("eco_tower_stat_players_tip"),
        Tile::of("eco_tower_stat_runs", number(stats.runs), "route")
            .noted(text_with(
                "eco_tower_kpi_best",
                &[("floor", &number(stats.best_floor))],
            ))
            .hinted("eco_tower_stat_runs_tip"),
        Tile::of(
            "eco_tower_insight_average",
            once_ended(decimal(insights.average_floor, 1)),
            "bar-chart",
        )
        .hinted("eco_tower_insight_average_tip"),
        Tile::of(
            "eco_tower_insight_deaths",
            once_ended(percent(insights.death_rate, 0)),
            "ghost",
        )
        .hinted("eco_tower_insight_deaths_tip"),
    ]
}

fn alerts(tower: &Tower, address: &str) -> Vec<Alert> {
    let action = |label, section: Section| Action {
        label: text(label),
        href: section.at(address, false),
    };
    let mut alerts = Vec::new();
    if !tower.settings.enabled {
        alerts.push(Alert {
            level: "info",
            text: text("eco_tower_alert_closed"),
            action: None,
        });
    }
    let deadliest = tower.insights.deadliest_floor.as_ref();
    if let Some(floor) = deadliest.filter(|floor| floor.deaths > 0) {
        let label = floor
            .label
            .clone()
            .unwrap_or_else(|| floor.floor.to_string());
        let name = if floor.name.is_empty() {
            String::new()
        } else {
            format!(" ({})", floor.name)
        };
        alerts.push(Alert {
            level: "danger",
            text: text_with(
                "eco_tower_alert_deadliest",
                &[
                    ("floor", &label),
                    ("name", &name),
                    ("count", &number(floor.deaths)),
                ],
            ),
            action: Some(action("eco_tower_alert_open_map", Section::Map)),
        });
    }
    if let Some(killer) = tower.insights.top_killers.first() {
        alerts.push(Alert {
            level: "warning",
            text: text_with(
                "eco_tower_alert_killer",
                &[("name", &killer.name), ("count", &number(killer.deaths))],
            ),
            action: Some(action("eco_tower_alert_open_lab", Section::Simulator)),
        });
    }
    alerts
}

impl Card {
    fn line(&self) -> CardLine {
        let has_variants = !self.variant.is_empty();
        let floor = if has_variants {
            format!("{}-{}", self.floor, self.variant)
        } else {
            self.floor.to_string()
        };
        let mut name = String::new();
        if has_variants {
            name = format!("({})", percent(self.chance, 0));
        }
        if !self.name.is_empty() {
            name = format!("{name} · {}", self.name).trim().to_owned();
        }
        let rate = if self.arrivals > 0 {
            self.deaths as f64 / self.arrivals as f64 * 100.0
        } else {
            0.0
        };
        CardLine {
            floor: text_with("eco_tower_milestone_floor", &[("floor", &floor)]),
            name,
            arrivals: number(self.arrivals),
            cleared: number(self.cleared),
            deaths: number(self.deaths),
            left: number(self.left),
            rate: rate.round() as i64,
            rate_label: if self.arrivals > 0 {
                percent(rate, 0)
            } else {
                "–".to_owned()
            },
        }
    }
}
