//! Who climbed the highest, since the season began and today.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{Tower, navigation::Section};
use crate::pages::dashboard::{
    economy::rpg::Known,
    shared::{
        measures::PageTab,
        page_links::link_to,
        translated_texts::{day, number, text, text_with},
    },
};

const DAILY: &str = "daily";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Climber {
    user_id: String,
    display_name: String,
    avatar_url: Option<String>,
    best_floor: i64,
    #[serde(default)]
    best_rooms: i64,
    total_runs: i64,
}

#[derive(Deserialize)]
pub struct Daily {
    leaderboard: Vec<DailyClimber>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DailyClimber {
    user_id: String,
    display_name: String,
    avatar_url: Option<String>,
    floors_cleared: i64,
    rooms_explored: i64,
}

#[derive(Serialize)]
pub struct Board {
    /// Empty without a climb of the day.
    tabs: Vec<PageTab>,
    title: String,
    icon: &'static str,
    description: String,
    empty: String,
    lines: Vec<Line>,
    /// `None` on the board of the day, and for who can't start one.
    season: Option<Season>,
}

/// Starts the board again.
#[derive(Serialize)]
struct Season {
    writes: String,
    question: String,
    explains: String,
}

/// One rank, as `rpg_tower_ranks` of `components/rpg/tower/shared.html` takes it.
#[derive(Serialize)]
pub struct Line {
    pub name: String,
    pub avatar: Option<String>,
    /// `None` for who may not see it.
    pub file: Option<String>,
    /// Out of 100, compared to the first.
    pub share: i64,
    pub details: Vec<Detail>,
    pub reached: String,
}

#[derive(Serialize)]
pub struct Detail {
    pub label: String,
    /// Empty without one.
    pub hint: String,
}

pub fn floor(floor: i64) -> String {
    text_with("eco_tower_milestone_floor", &[("floor", &number(floor))])
}

/// How far `floor` is, out of 100, on the way to `top`.
pub fn share(floor: i64, top: i64) -> i64 {
    (floor * 100 / top.max(1)).clamp(0, 100)
}

fn rooms(count: i64) -> String {
    text_with("eco_tower_leaderboard_rooms", &[("rooms", &number(count))])
}

fn file(user_id: &str, known: &Known) -> Option<String> {
    let file = format!("/members/{user_id}");
    known
        .shows_files
        .then(|| link_to(known.visit.guild_id(), &file))
}

/// The first `most` of the season; `in_full`: with their climbs and their rooms.
pub fn season(tower: &Tower, most: usize, in_full: bool, known: &Known) -> Vec<Line> {
    let top = tower
        .leaderboard
        .first()
        .map_or(1, |first| first.best_floor);
    tower
        .leaderboard
        .iter()
        .take(most)
        .map(|climber| {
            let mut details = Vec::new();
            if in_full {
                let runs = number(climber.total_runs);
                details.push(Detail {
                    label: text_with("eco_tower_leaderboard_runs", &[("runs", &runs)]),
                    hint: String::new(),
                });
            }
            if in_full && climber.best_rooms > 0 {
                details.push(Detail {
                    label: rooms(climber.best_rooms),
                    hint: text("eco_tower_leaderboard_rooms_tip"),
                });
            }
            Line {
                name: climber.display_name.clone(),
                avatar: climber.avatar_url.clone(),
                file: file(&climber.user_id, known),
                share: share(climber.best_floor, top),
                details,
                reached: floor(climber.best_floor),
            }
        })
        .collect()
}

impl DailyClimber {
    fn line(&self, known: &Known) -> Line {
        Line {
            name: self.display_name.clone(),
            avatar: self.avatar_url.clone(),
            file: file(&self.user_id, known),
            share: 0,
            details: vec![Detail {
                label: rooms(self.rooms_explored),
                hint: String::new(),
            }],
            reached: floor(self.floors_cleared),
        }
    }
}

impl Board {
    pub fn of(tower: &Tower, known: &Known) -> Self {
        let settings = &tower.settings;
        let is_daily = settings.daily_enabled && known.asked.part.as_deref() == Some(DAILY);
        let address = Section::Board.at(known.address, false);
        let tab = |label, icon, href, active| PageTab {
            label: text(label),
            icon,
            href,
            active,
        };
        let tabs = if settings.daily_enabled {
            vec![
                tab(
                    "eco_tower_board_season",
                    "crown",
                    address.clone(),
                    !is_daily,
                ),
                tab(
                    "eco_tower_daily_board_title",
                    "calendar",
                    format!("{address}&part={DAILY}"),
                    is_daily,
                ),
            ]
        } else {
            Vec::new()
        };
        if is_daily {
            return Self {
                tabs,
                title: text("eco_tower_daily_board_title"),
                icon: "calendar",
                description: text("eco_tower_daily_desc"),
                empty: text("eco_tower_daily_board_empty"),
                lines: tower
                    .daily
                    .leaderboard
                    .iter()
                    .map(|climber| climber.line(known))
                    .collect(),
                season: None,
            };
        }
        // The bot answers 1970 while there was none.
        let started = settings
            .season_started_at
            .filter(|date| date.timestamp() > 0);
        Self {
            tabs,
            title: text("eco_tower_leaderboard_title"),
            icon: "crown",
            description: started.map_or_else(
                || text("eco_tower_season_first"),
                |date| {
                    text_with(
                        "eco_tower_season_since",
                        &[("date", &day(&date, &known.zone))],
                    )
                },
            ),
            empty: text("eco_tower_leaderboard_empty"),
            lines: season(tower, usize::MAX, true, known),
            season: known.may_manage.then(|| Season {
                writes: format!("POST {}/tower/season", known.api),
                question: format!(
                    "{}\n\n{}",
                    text("eco_tower_season_confirm"),
                    text("eco_tower_season_confirm_desc")
                ),
                explains: text("eco_tower_season_confirm_desc"),
            }),
        }
    }
}

/// The body that empties the tower: of its players, or of everything.
pub fn reset(everything: bool) -> String {
    json!({ "everything": everything }).to_string()
}
