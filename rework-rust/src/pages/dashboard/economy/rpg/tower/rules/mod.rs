//! How the tower is climbed: what a player keeps when they come in, how hard it
//! gets, what a climb gives.
mod difficulty;

use runique::prelude::*;

use super::{Read, clan::ClanTower, leaderboards::floor};
use crate::{Known, figures::Figure};
use difficulty::{INHERITED, More, OF_TITLES};
use tools::{
    forms::form_choices::{Choice, with_missing_ids},
    writing::translated_texts::{number, text, text_with},
};

/// The strengths, and the floors, whose figures are shown beside the form.
const SHOWN_STRENGTHS: [i64; 4] = [20, 2_000, 200_000, 20_000_000];

pub const SHOWN_FLOORS: [i64; 4] = [1, 10, 25, 50];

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
pub struct Rules<'a> {
    name: &'a str,
    emoji: &'a str,
    description: &'a str,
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
    channel: &'a str,
    currency: &'a str,
    currency_emoji: &'a str,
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

#[derive(Serialize)]
struct ClanCard {
    is_on: bool,
    /// Said while it is on, and while it is off.
    texts: [String; 2],
    /// The server has no clans.
    is_missing_clans: bool,
}

#[derive(Serialize)]
struct Reset {
    address: String,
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

impl ClanCard {
    fn of(clan: &ClanTower) -> Self {
        Self {
            is_on: clan.settings.enabled,
            texts: ["eco_tower_clan_card_on", "eco_tower_clan_card_off"].map(text),
            is_missing_clans: !clan.clans_enabled,
        }
    }
}

impl Reset {
    fn of(everything: bool, home: &str) -> Self {
        let (what, label, question, explains, icon) = if everything {
            (
                "everything",
                "eco_tower_reset_all_btn",
                "eco_tower_reset_all_confirm",
                "eco_tower_reset_all_confirm_desc",
                "trash-2",
            )
        } else {
            (
                "players",
                "eco_tower_reset_players_btn",
                "eco_tower_reset_players_confirm",
                "eco_tower_reset_players_confirm_desc",
                "users",
            )
        };
        Self {
            address: format!("{home}/tower/{what}/reset"),
            label: text(label),
            icon,
            question: format!("{}\n\n{}", text(question), text(explains)),
        }
    }
}

impl<'a> Rules<'a> {
    pub fn of(read: &'a Read, known: &Known) -> Self {
        let settings = &read.tower.settings;
        let channel = settings.announce_channel_id.as_deref();
        let compressed = settings.is_compressed();
        Self {
            name: &settings.name,
            emoji: &settings.emoji,
            description: &settings.description,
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
            channels: with_missing_ids(read.channels.clone(), channel.into_iter(), "#"),
            channel: channel.unwrap_or_default(),
            currency: &settings.currency_name,
            currency_emoji: &settings.currency_emoji,
            shards: settings.shards(),
            more_shards: More::of(settings.more_shards()),
            clan: read.clan.as_ref().map(ClanCard::of),
            resets: if known.may_manage {
                vec![Reset::of(false, known.home), Reset::of(true, known.home)]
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
