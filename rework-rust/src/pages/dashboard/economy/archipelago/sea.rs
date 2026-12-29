//! The sea as `guild_economy` tells it, then as the page shows it.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{Config, SIZES};
use tools::writing::{
    clock,
    translated_texts::{number, text, text_with},
};

/// `GET /archipelago`
#[derive(Deserialize)]
pub(super) struct Answer {
    pub(super) config: Config,
    pub(super) sea: Option<Sea>,
    pub(super) leaderboard: Vec<Ranked>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Sea {
    number: i64,
    name: String,
    size: String,
    theme: String,
    started_at: DateTime<Utc>,
    completed_at: Option<DateTime<Utc>>,
    percent: f64,
    days_left: Option<i64>,
    sailors: i64,
    islands: Islands,
    lighthouses: Lighthouses,
    krakens: Krakens,
    town: Town,
}

#[derive(Deserialize)]
struct Islands {
    found: i64,
    total: i64,
}

#[derive(Deserialize)]
struct Lighthouses {
    lit: i64,
    total: i64,
}

#[derive(Deserialize)]
struct Krakens {
    beaten: i64,
    total: i64,
}

#[derive(Deserialize)]
struct Town {
    stage: u8,
    gifts: i64,
    next: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Ranked {
    user_id: String,
    renown: i64,
    display_name: Option<String>,
    avatar_url: Option<String>,
}

#[derive(Serialize)]
pub(super) struct ShownSea {
    number: i64,
    title: String,
    description: String,
    percent: f64,
    is_over: bool,
    time_left: String,
    sailors: String,
    islands: String,
    lighthouses: String,
    krakens: String,
    town: String,
    town_label: String,
}

#[derive(Serialize)]
pub(super) struct Explorer {
    name: String,
    avatar_url: String,
    renown: String,
}

impl Sea {
    pub(super) fn shown(&self, zone: &Tz) -> ShownSea {
        ShownSea {
            number: self.number,
            title: text_with("arcp_sea_title", &[("name", &self.name)]),
            description: self.description(zone),
            percent: self.percent,
            is_over: self.completed_at.is_some(),
            time_left: match self.days_left {
                Some(days) => text_with("arcp_days_left", &[("count", &days.to_string())]),
                None => text("arcp_days_unknown"),
            },
            sailors: self.sailors.to_string(),
            islands: format!("{} / {}", self.islands.found, self.islands.total),
            lighthouses: format!("{} / {}", self.lighthouses.lit, self.lighthouses.total),
            krakens: format!("{} / {}", self.krakens.beaten, self.krakens.total),
            town: text(&format!("arcp_town_{}", self.town.stage)),
            town_label: match self.town.next {
                Some(next) => text_with(
                    "arcp_stat_town",
                    &[
                        ("gifts", &self.town.gifts.to_string()),
                        ("next", &next.to_string()),
                    ],
                ),
                None => text("arcp_stat_town_done"),
            },
        }
    }

    fn description(&self, zone: &Tz) -> String {
        let day = |at: &DateTime<Utc>| clock::day_and_year(at.with_timezone(zone).date_naive());
        if let Some(ended) = &self.completed_at {
            let name = if self.percent < 100.0 {
                "arcp_sea_closed"
            } else {
                "arcp_sea_done"
            };
            return text_with(name, &[("date", &day(ended))]);
        }
        let size = SIZES.iter().find(|(size, ..)| *size == self.size);
        text_with(
            "arcp_sea_since",
            &[
                ("number", &self.number.to_string()),
                (
                    "size",
                    &size.map(|(_, name, _)| text(name)).unwrap_or_default(),
                ),
                ("theme", &text(theme_name(&self.theme))),
                ("date", &day(&self.started_at)),
            ],
        )
    }

    /// `is_announced`: whether a channel is picked for the announcements.
    pub(super) fn closing_question(&self, is_announced: bool) -> String {
        let impact = |name| format!("• {}", text(name));
        [
            text_with("arcp_close_title", &[("name", &self.name)]),
            String::new(),
            text("arcp_close_desc"),
            impact("arcp_close_impact_bonus"),
            impact("arcp_close_impact_kept"),
            impact(if is_announced {
                "arcp_close_impact_announced"
            } else {
                "arcp_close_impact_silent"
            }),
        ]
        .join("\n")
    }
}

fn theme_name(theme: &str) -> &'static str {
    match theme {
        "ICE" => "arcp_theme_ice",
        "MIST" => "arcp_theme_mist",
        "CORAL" => "arcp_theme_coral",
        "FIRE" => "arcp_theme_fire",
        _ => "arcp_theme_sunny",
    }
}

impl From<Ranked> for Explorer {
    fn from(ranked: Ranked) -> Self {
        Self {
            // Who left the server has no name any more.
            name: ranked.display_name.unwrap_or(ranked.user_id),
            avatar_url: ranked.avatar_url.unwrap_or_default(),
            renown: text_with("arcp_renown", &[("count", &number(ranked.renown))]),
        }
    }
}
