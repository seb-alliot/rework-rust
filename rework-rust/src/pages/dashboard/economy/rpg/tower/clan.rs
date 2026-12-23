//! The tower of the clans: open some days a week, each clan climbs it on its own
//! side, and what they reach pays the clan. The bot keeps what isn't sent.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{
    leaderboards::{Detail, Line, floor, share},
    overview::Tile,
    rules::Way,
    settings::Change,
};
use crate::pages::dashboard::{
    economy::rpg::{Known, figures::Figure},
    shared::{
        form_choices::{self, Choice, SelectOption, keeping},
        translated_texts::{day_and_time, number, text, text_with},
    },
};

const DAYS: i64 = 7;
/// In hours: the bot takes whole days.
const DURATIONS: [i64; 4] = [24, 48, 72, 96];
const MOST_AWARDS: usize = 5;

/// The bot's own limits (`rpgClanTowerPolicy.ts`).
const HOUR: (i64, i64) = (0, 23);
const PER_FLOOR: (i64, i64) = (0, 1000);
const PODIUM: (i64, i64) = (0, 100_000);
const MILESTONE: (i64, i64) = (1, 10_000);

/// `/economy/tower/clan`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClanTower {
    pub settings: ClanSettings,
    pub clans_enabled: bool,
    /// `None` while it is closed.
    current: Option<Week>,
    last: Option<LastWeek>,
    next_opens_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClanSettings {
    pub enabled: bool,
    pub name: String,
    pub floors_after: String,
    generated_fog: bool,
    /// From Sunday, `0`.
    weekday: i64,
    hour: i64,
    duration_hours: i64,
    points_per_floor: i64,
    /// From the first.
    podium_points: Vec<i64>,
    /// How many floors a clan climbs, all its members together.
    milestones: Vec<i64>,
    announce_channel_id: Option<String>,
    #[serde(default)]
    pub floors: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Week {
    ends_at: DateTime<Utc>,
    /// The first one first.
    standings: Vec<Standing>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Standing {
    name: String,
    floors: i64,
    #[serde(default)]
    climbers: Vec<Climber>,
    total_floors: Option<i64>,
    #[serde(default)]
    milestones: i64,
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

#[derive(Serialize)]
pub struct ClanOverview {
    is_missing_clans: bool,
    figures: Vec<Tile>,
    last: Option<Awards>,
}

#[derive(Serialize)]
pub struct ClanBoard {
    is_missing_clans: bool,
    description: String,
    is_open: bool,
    ranks: Vec<Line>,
    last: Option<Awards>,
}

/// What the last week paid.
#[derive(Serialize)]
struct Awards {
    title: String,
    ranks: Vec<Line>,
}

#[derive(Serialize)]
pub struct ClanRules {
    is_missing_clans: bool,
    writes: String,
    name: String,
    channels: Vec<Choice>,
    channel: String,
    days: Vec<SelectOption>,
    hour: [Figure; 1],
    durations: Vec<SelectOption>,
    afters: [Way; 2],
    is_fogged: bool,
}

#[derive(Serialize)]
pub struct ClanRewards {
    is_missing_clans: bool,
    writes: String,
    per_floor: [Figure; 1],
    podium: Vec<Figure>,
    milestones: Vec<Figure>,
}

impl ClanTower {
    fn writes(api: &str) -> String {
        format!("POST {api}/tower/clan")
    }

    pub fn switch(&self, api: &str) -> Change {
        Change {
            writes: Self::writes(api),
            body: json!({ "enabled": !self.settings.enabled }).to_string(),
            is_on: self.settings.enabled,
        }
    }

    /// When it opens, while it is closed.
    fn next(&self, known: &Known) -> String {
        if !self.settings.enabled {
            return text("eco_clan_tower_off");
        }
        let start = self.next_opens_at.as_ref();
        let start = start.map_or_else(|| "–".to_owned(), |date| day_and_time(date, &known.zone));
        text_with("eco_clan_tower_next", &[("start", &start)])
    }

    fn awards(&self, known: &Known) -> Option<Awards> {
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
    fn rank(&self) -> Line {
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
    fn rank(&self, top: i64) -> Line {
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

impl ClanOverview {
    pub fn of(clan: &ClanTower, known: &Known) -> Self {
        let week = clan.current.as_ref();
        let first = week.and_then(|week| week.standings.first());
        let none = || "–".to_owned();
        let end = week.map(|week| day_and_time(&week.ends_at, &known.zone));
        let note = if end.is_some() {
            text("eco_clan_tower_kpi_until")
        } else {
            clan.next(known)
        };
        let clans = week.map_or(0, |week| week.standings.len());
        Self {
            is_missing_clans: !clan.clans_enabled,
            figures: vec![
                Tile::of(
                    "eco_clan_tower_current_title",
                    end.unwrap_or_else(none),
                    "clock",
                )
                .noted(note),
                Tile::of("eco_clan_tower_kpi_clans", clans.to_string(), "users"),
                Tile::of(
                    "eco_clan_tower_kpi_leader",
                    first.map_or_else(none, |first| first.name.clone()),
                    "crown",
                )
                .noted(first.map(|first| floor(first.floors)).unwrap_or_default()),
            ],
            last: clan.awards(known),
        }
    }
}

impl ClanBoard {
    pub fn of(clan: &ClanTower, known: &Known) -> Self {
        let week = clan.current.as_ref();
        let standings = week.map(|week| week.standings.as_slice());
        let standings = standings.unwrap_or_default();
        let top = standings.first().map_or(1, |first| first.floors);
        Self {
            is_missing_clans: !clan.clans_enabled,
            description: match week {
                Some(week) => text_with(
                    "eco_clan_tower_current_until",
                    &[("end", &day_and_time(&week.ends_at, &known.zone))],
                ),
                None => clan.next(known),
            },
            is_open: week.is_some(),
            ranks: standings.iter().map(|clan| clan.rank(top)).collect(),
            last: clan.awards(known),
        }
    }
}

impl ClanRules {
    pub async fn of(clan: &ClanTower, known: &Known<'_>) -> Self {
        let settings = &clan.settings;
        let channels = form_choices::writable_channels(known.visit).await;
        let channel = &settings.announce_channel_id;
        Self {
            is_missing_clans: !clan.clans_enabled,
            writes: ClanTower::writes(known.api),
            name: settings.name.clone(),
            channels: keeping(channels.unwrap_or_default(), &[channel], "#"),
            channel: channel.clone().unwrap_or_default(),
            days: (0..DAYS)
                .map(|day| {
                    SelectOption::of(
                        &day.to_string(),
                        &format!("eco_clan_tower_day_{day}"),
                        day == settings.weekday,
                    )
                })
                .collect(),
            hour: [
                Figure::of("hour", "eco_clan_tower_hour", settings.hour, HOUR)
                    .hinted("eco_clan_tower_attempts_hint"),
            ],
            durations: durations(settings.duration_hours),
            afters: Way::afters(&settings.floors_after),
            is_fogged: settings.generated_fog,
        }
    }
}

/// `picked`: the one of the settings, offered even when it isn't whole days.
fn durations(picked: i64) -> Vec<SelectOption> {
    let mut hours = DURATIONS.to_vec();
    if !hours.contains(&picked) {
        hours.push(picked);
        hours.sort_unstable();
    }
    hours
        .into_iter()
        .map(|hours| SelectOption {
            value: hours.to_string(),
            label: format!("{hours} h"),
            picked: hours == picked,
        })
        .collect()
}

impl ClanRewards {
    pub fn of(clan: &ClanTower, known: &Known) -> Self {
        let settings = &clan.settings;
        let ranked = |rank: usize| rank.to_string();
        Self {
            is_missing_clans: !clan.clans_enabled,
            writes: ClanTower::writes(known.api),
            per_floor: [Figure::of(
                "pointsPerFloor",
                "eco_clan_tower_per_floor",
                settings.points_per_floor,
                PER_FLOOR,
            )
            .hinted("eco_clan_tower_per_floor_hint")],
            podium: (1..)
                .zip(&settings.podium_points)
                .map(|(rank, points)| {
                    let label = text_with("eco_clan_tower_podium", &[("rank", &ranked(rank))]);
                    Figure::labelled("podiumPoints", label, *points, PODIUM)
                })
                .collect(),
            milestones: (1..)
                .zip(&settings.milestones)
                .map(|(rank, floors)| {
                    let bonus = text(&format!("eco_clan_tower_milestone_bonus_{rank}"));
                    let label = text_with(
                        "eco_clan_tower_milestone",
                        &[("rank", &ranked(rank)), ("bonus", &bonus)],
                    );
                    Figure::labelled("milestones", label, *floors, MILESTONE)
                })
                .collect(),
        }
    }
}
