//! The tower of the clans, as the bot keeps it.
use runique::prelude::{serde_json::Value, *};

use super::{Awards, rules_and_rewards::MOST_AWARDS};
use crate::{
    Known,
    tower::leaderboards::{Detail, Line, floor, share},
};
use pages_core::dashboard::shared::writing::translated_texts::{
    day_and_time, number, text, text_with,
};

/// `/economy/tower/clan`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClanTower {
    pub settings: ClanSettings,
    pub clans_enabled: bool,
    /// `None` while it is closed.
    pub(super) current: Option<Week>,
    last: Option<LastWeek>,
    next_opens_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClanSettings {
    pub enabled: bool,
    pub name: String,
    pub floors_after: String,
    pub(super) generated_fog: bool,
    /// From Sunday, `0`.
    pub(super) weekday: i64,
    pub(super) hour: i64,
    pub(super) duration_hours: i64,
    pub(super) points_per_floor: i64,
    /// From the first.
    pub(super) podium_points: Vec<i64>,
    /// How many floors a clan climbs, all its members together.
    pub(super) milestones: Vec<i64>,
    pub(super) announce_channel_id: Option<String>,
    #[serde(default)]
    pub floors: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Week {
    pub(super) ends_at: DateTime<Utc>,
    /// The first one first.
    pub(super) standings: Vec<Standing>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Standing {
    pub(super) name: String,
    pub(super) floors: i64,
    #[serde(default)]
    climbers: Vec<Climber>,
    total_floors: Option<i64>,
    #[serde(default)]
    pub(super) milestones: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Climber {
    user_id: String,
    floors: i64,
    display_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LastWeek {
    ends_at: DateTime<Utc>,
    results: Option<Results>,
}

#[derive(Deserialize)]
struct Results {
    #[serde(default)]
    awards: Vec<Award>,
}

#[derive(Deserialize)]
struct Award {
    name: String,
    floors: i64,
    total: i64,
}

impl ClanTower {
    /// When it opens, while it is closed.
    pub(super) fn next(&self, known: &Known) -> String {
        if !self.settings.enabled {
            return text("eco_clan_tower_off");
        }
        let start = self.next_opens_at.as_ref();
        let start = start.map_or_else(|| "–".to_owned(), |date| day_and_time(date, &known.zone));
        text_with("eco_clan_tower_next", &[("start", &start)])
    }

    pub(super) fn awards(&self, known: &Known) -> Option<Awards> {
        let last = self.last.as_ref()?;
        let awards = &last.results.as_ref()?.awards;
        if awards.is_empty() {
            return None;
        }
        Some(Awards {
            title: text_with(
                "eco_clan_tower_last_title",
                &[("end", &day_and_time(&last.ends_at, &known.zone))],
            ),
            ranks: awards.iter().take(MOST_AWARDS).map(Award::rank).collect(),
        })
    }
}

impl Award {
    pub(super) fn rank(&self) -> Line {
        Line {
            name: self.name.clone(),
            avatar: None,
            file: None,
            share: 0,
            details: vec![Detail {
                label: format!("+{}", number(self.total)),
                hint: String::new(),
            }],
            reached: floor(self.floors),
        }
    }
}

impl Standing {
    pub(super) fn rank(&self, top: i64) -> Line {
        let mut details = Vec::new();
        if let Some(total) = self.total_floors {
            details.push(Detail {
                label: text_with(
                    "eco_clan_tower_total",
                    &[
                        ("floors", &number(total)),
                        ("reached", &self.milestones.to_string()),
                    ],
                ),
                hint: text("eco_clan_tower_total_tip"),
            });
        }
        if let Some(first) = self.climbers.first() {
            let name = first.display_name.as_ref().unwrap_or(&first.user_id);
            details.push(Detail {
                label: format!("{name} · {}", number(first.floors)),
                hint: String::new(),
            });
        }
        Line {
            name: self.name.clone(),
            avatar: None,
            file: None,
            share: share(self.floors, top),
            details,
            reached: floor(self.floors),
        }
    }
}
