//! How the tower is climbed: what a player keeps when they come in, how hard it
//! gets, what a climb gives.
use runique::prelude::*;

use super::{
    clan::ClanTower,
    leaderboards::{self, floor},
    settings::{Change, Settings},
};
use crate::pages::dashboard::{
    economy::rpg::{Known, figures::Figure},
    shared::{
        form_choices::{self, Choice, keeping},
        translated_texts::{number, text, text_with},
    },
};

/// The strengths, and the floors, whose figures are shown beside the form.
const SHOWN_STRENGTHS: [i64; 4] = [20, 2_000, 200_000, 20_000_000];
pub const SHOWN_FLOORS: [i64; 4] = [1, 10, 25, 50];

/// The bot's own limits (`rpgTowerPolicy.ts`).
const INHERITED: (i64, i64) = (0, 300);
const OF_TITLES: (i64, i64) = (0, 200);
const GROWTH: (i64, i64) = (1, 30);
const BLESSING_EVERY: (i64, i64) = (0, 20);
const MOST_BLESSINGS: (i64, i64) = (1, 12);
const IDLE: (i64, i64) = (5, 1440);
const SHARDS: (i64, i64) = (0, 1000);
const SHARD_CAP: (i64, i64) = (0, 1_000_000);
const PERCENT: (i64, i64) = (0, 100);

const GUIDE: [&str; 7] = [
    "eco_tower_guide_floor",
    "eco_tower_guide_boss",
    "eco_tower_guide_growth",
    "eco_tower_guide_combat",
    "eco_tower_guide_depth",
    "eco_tower_guide_milestones",
    "eco_tower_guide_start",
];

#[derive(Serialize)]
pub struct Rules {
    writes: String,
    /// What this form leaves out.
    kept: String,
    name: String,
    emoji: String,
    description: String,
    is_daily: bool,
    guide: Vec<String>,
    entries: [Way; 2],
    is_compressed: bool,
    inherited: [Figure; 1],
    of_titles: [Figure; 1],
    difficulty: [Figure; 2],
    more_difficulty: More,
    afters: [Way; 2],
    is_fogged: bool,
    channels: Vec<Choice>,
    channel: String,
    currency: String,
    currency_emoji: String,
    shards: [Figure; 2],
    more_shards: More,
    clan: Option<ClanCard>,
    resets: Vec<Reset>,
    strengths: Vec<Shown>,
    floors: Vec<Shown>,
}

/// One of two ways to do something.
#[derive(Serialize)]
pub struct Way {
    value: &'static str,
    title: String,
    description: String,
    is_picked: bool,
}

/// Settings shown on demand.
#[derive(Serialize)]
struct More {
    label: String,
    figures: Vec<Figure>,
}

#[derive(Serialize)]
struct ClanCard {
    switch: Change,
    text: String,
    /// The server has no clans.
    is_missing_clans: bool,
}

#[derive(Serialize)]
struct Reset {
    writes: String,
    body: String,
    label: String,
    icon: &'static str,
    question: String,
}

/// A line of the preview: the page's script works out its figures.
#[derive(Serialize)]
struct Shown {
    label: String,
    value: i64,
}

impl Way {
    pub fn of(value: &'static str, title: &str, is_picked: bool) -> Self {
        Self {
            value,
            title: text(title),
            description: text(&format!("{title}_desc")),
            is_picked,
        }
    }

    /// What follows the last drawn floor.
    pub fn afters(picked: &str) -> [Self; 2] {
        let loops = picked == "LOOP";
        [
            Self::of("GENERATE", "eco_tower_floors_after_generate", !loops),
            Self::of("LOOP", "eco_tower_floors_after_loop", loops),
        ]
    }
}

impl More {
    fn of(figures: Vec<Figure>) -> Self {
        Self {
            label: text_with(
                "eco_tower_advanced_show",
                &[("count", &figures.len().to_string())],
            ),
            figures,
        }
    }
}

impl ClanCard {
    fn of(clan: &ClanTower, api: &str) -> Self {
        Self {
            switch: clan.switch(api),
            text: text(if clan.settings.enabled {
                "eco_tower_clan_card_on"
            } else {
                "eco_tower_clan_card_off"
            }),
            is_missing_clans: !clan.clans_enabled,
        }
    }
}

impl Reset {
    fn of(everything: bool, api: &str) -> Self {
        let (label, question, explains, icon) = if everything {
            (
                "eco_tower_reset_all_btn",
                "eco_tower_reset_all_confirm",
                "eco_tower_reset_all_confirm_desc",
                "trash-2",
            )
        } else {
            (
                "eco_tower_reset_players_btn",
                "eco_tower_reset_players_confirm",
                "eco_tower_reset_players_confirm_desc",
                "users",
            )
        };
        Self {
            writes: format!("POST {api}/tower/reset"),
            body: leaderboards::reset(everything),
            label: text(label),
            icon,
            question: format!("{}\n\n{}", text(question), text(explains)),
        }
    }
}

impl Rules {
    pub async fn of(settings: &Settings, clan: Option<&ClanTower>, known: &Known<'_>) -> Self {
        let channels = form_choices::writable_channels(known.visit).await;
        let channel = &settings.announce_channel_id;
        let compressed = settings.is_compressed();
        Self {
            writes: Settings::writes(known.api),
            kept: settings.with(|_| {}),
            name: settings.name.clone(),
            emoji: settings.emoji.clone(),
            description: settings.description.clone(),
            is_daily: settings.daily_enabled,
            guide: GUIDE.into_iter().map(text).collect(),
            entries: [
                Way::of("COMPRESSED", "eco_tower_mode_compressed", compressed),
                Way::of("RESET", "eco_tower_mode_reset", !compressed),
            ],
            is_compressed: compressed,
            inherited: [Figure::of(
                "inheritCapPercent",
                "eco_tower_field_inherit",
                settings.inherit_cap_percent,
                INHERITED,
            )
            .hinted("eco_tower_field_inherit_hint")],
            of_titles: [Figure::of(
                "titleCapPercent",
                "eco_tower_field_title_cap",
                settings.title_cap_percent,
                OF_TITLES,
            )
            .hinted("eco_tower_field_title_cap_hint")],
            difficulty: settings.difficulty(),
            more_difficulty: More::of(settings.more_difficulty()),
            afters: Way::afters(&settings.floors_after),
            is_fogged: settings.generated_fog,
            channels: keeping(channels.unwrap_or_default(), &[channel], "#"),
            channel: channel.clone().unwrap_or_default(),
            currency: settings.currency_name.clone(),
            currency_emoji: settings.currency_emoji.clone(),
            shards: settings.shards(),
            more_shards: More::of(settings.more_shards()),
            clan: clan.map(|clan| ClanCard::of(clan, known.api)),
            resets: if known.may_manage {
                vec![Reset::of(false, known.api), Reset::of(true, known.api)]
            } else {
                Vec::new()
            },
            strengths: SHOWN_STRENGTHS
                .into_iter()
                .map(|value| Shown {
                    label: text_with("eco_tower_preview_rpg", &[("value", &number(value))]),
                    value,
                })
                .collect(),
            floors: SHOWN_FLOORS
                .into_iter()
                .map(|value| Shown {
                    label: floor(value),
                    value,
                })
                .collect(),
        }
    }
}

impl Settings {
    fn difficulty(&self) -> [Figure; 2] {
        [
            Figure::of(
                "floorGrowthPercent",
                "eco_tower_field_growth",
                self.floor_growth_percent,
                GROWTH,
            )
            .hinted("eco_tower_field_growth_hint"),
            Figure::of(
                "blessingEvery",
                "eco_tower_field_blessing",
                self.blessing_every,
                BLESSING_EVERY,
            )
            .hinted("eco_tower_field_blessing_map_hint"),
        ]
    }

    fn more_difficulty(&self) -> Vec<Figure> {
        vec![
            Figure::of(
                "maxBlessings",
                "eco_tower_field_max_blessings",
                self.max_blessings,
                MOST_BLESSINGS,
            )
            .hinted("eco_tower_field_max_blessings_hint"),
            Figure::of(
                "idleTimeoutMinutes",
                "eco_tower_field_idle",
                self.idle_timeout_minutes,
                IDLE,
            )
            .hinted("eco_tower_field_idle_hint"),
        ]
    }

    fn shards(&self) -> [Figure; 2] {
        [
            Figure::of(
                "shardsPerFloor",
                "eco_tower_field_shards",
                self.shards_per_floor,
                SHARDS,
            )
            .hinted("eco_tower_field_shards_hint"),
            Figure::of(
                "deathShardPercent",
                "eco_tower_field_death",
                self.death_shard_percent,
                PERCENT,
            )
            .hinted("eco_tower_field_death_hint"),
        ]
    }

    fn more_shards(&self) -> Vec<Figure> {
        vec![
            Figure::of(
                "shardsPerRoom",
                "eco_tower_field_shards_room",
                self.shards_per_room,
                SHARDS,
            )
            .hinted("eco_tower_field_shards_room_hint"),
            Figure::of(
                "leaveShardPercent",
                "eco_tower_field_leave",
                self.leave_shard_percent,
                PERCENT,
            )
            .hinted("eco_tower_field_leave_hint"),
            Figure::of(
                "weeklyShardCap",
                "eco_tower_field_cap",
                self.weekly_shard_cap,
                SHARD_CAP,
            )
            .hinted("eco_tower_field_cap_hint"),
            Figure::of(
                "skillPrice",
                "eco_tower_field_skill_price",
                self.skill_price,
                SHARDS,
            )
            .hinted("eco_tower_field_skill_price_hint"),
        ]
    }
}
