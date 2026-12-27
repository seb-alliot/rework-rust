//! The form of a dungeon.
use runique::prelude::*;

use super::{
    Read,
    bot_answers::{Boss, Dungeon},
    cards::{level_label, missing},
};
use crate::{
    Known,
    figures::Figure,
    kept::kept,
    prizes::{Names, Offered, Prizes},
};
use guild_economy::formulaires::MOST_FLOORS;
use tools::{
    discord::emojis::Emojis,
    writing::translated_texts::{number, text, text_with, without_custom_emoji},
};

/// The bot's own limits.
const LEVEL: (i64, i64) = (1, 1000);

const ENERGY: (i64, i64) = (0, 1000);

const WAIT: (i64, i64) = (0, 720);

const CHEST: Names = Names {
    coins: "completionCoins",
    xp: "completionXp",
    item: "completionItemName",
    title: "completionTitleId",
    role: "completionRoleId",
};

const FIRST_CLEAR: Names = Names {
    coins: "firstClearCoins",
    xp: "firstClearXp",
    item: "firstClearItemName",
    title: "firstClearTitleId",
    role: "firstClearRoleId",
};

#[derive(Serialize)]
pub struct Form<'a> {
    title: String,
    saves: String,
    /// Gives one more floor.
    adds: String,
    kept: String,
    name: &'a str,
    emoji: &'a str,
    description: &'a str,
    figures: [Figure; 3],
    floors: &'a [String],
    most_floors: usize,
    /// `Floors ({count}/10)`: the page's script counts, and sums the next one.
    floors_title: String,
    totals: String,
    bosses: Vec<Offer<'a>>,
    chest: Prizes<'a>,
    has_first_clear: bool,
    first_clear: Prizes<'a>,
    offered: Offered,
    is_on: bool,
    emojis: Emojis,
}

/// A boss, and what the script sums.
#[derive(Default, Serialize)]
struct Offer<'a> {
    name: &'a str,
    label: String,
    level: i64,
    health: i64,
    xp: i64,
    coins: i64,
}

/// What the form leaves out: a part that is off is sent as nothing.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct NoFirstClear {
    first_clear_coins: i64,
    first_clear_xp: i64,
    first_clear_item_name: Option<String>,
    first_clear_title_id: Option<String>,
    first_clear_role_id: Option<String>,
}

impl<'a> Form<'a> {
    pub(super) fn of(edited: Option<&'a Dungeon>, read: &'a Read, known: &Known) -> Self {
        let chest = edited.map(Dungeon::chest).unwrap_or_default();
        let first_clear = edited.map(Dungeon::first_clear).unwrap_or_default();
        let xp = text("eco_dungeon_rpg_xp");
        let id = edited.map(|dungeon| dungeon.id.as_str());
        let floors = edited.map_or(&[][..], |dungeon| &dungeon.boss_names);
        let most_floors = read.answer.limits.floors_max.min(MOST_FLOORS);
        Self {
            title: text(if edited.is_some() {
                "eco_dungeon_modal_edit"
            } else {
                "eco_dungeon_modal_new"
            }),
            saves: format!("{}/dungeons/save", known.home),
            adds: known.adds("dungeons", id),
            kept: kept(id, NoFirstClear::default()),
            name: edited.map_or("", |dungeon| &dungeon.name),
            emoji: edited.map_or("🏰", |dungeon| &dungeon.emoji),
            description: edited.map_or("", |dungeon| &dungeon.description),
            figures: figures(edited),
            floors,
            most_floors,
            floors_title: text_with(
                "eco_dungeon_floors_title",
                &[("max", &most_floors.to_string())],
            ),
            totals: text_with(
                "eco_dungeon_totals",
                &[("currency", &known.config.currency_name)],
            ),
            bosses: offers(&read.answer.bosses, floors),
            has_first_clear: !first_clear.is_empty(),
            offered: Offered::of(
                &[&chest, &first_clear],
                &read.items,
                &read.titles,
                &read.roles,
            ),
            chest: Prizes::of(&chest, &CHEST, xp.clone(), known),
            first_clear: Prizes::of(&first_clear, &FIRST_CLEAR, xp, known),
            is_on: edited.is_none_or(|dungeon| dungeon.enabled),
            emojis: Emojis::of(known.visit.guild_id()),
        }
    }
}

fn figures(edited: Option<&Dungeon>) -> [Figure; 3] {
    [
        Figure::of(
            "levelRequired",
            "eco_dungeon_field_level",
            edited.map_or(1, |dungeon| dungeon.level_required),
            LEVEL,
        ),
        Figure::of(
            "energyCost",
            "eco_dungeon_field_energy",
            edited.map_or(40, |dungeon| dungeon.energy_cost),
            ENERGY,
        ),
        Figure::of(
            "cooldownHours",
            "eco_dungeon_field_cooldown",
            edited.map_or(24, |dungeon| dungeon.cooldown_hours),
            WAIT,
        )
        .hinted("eco_dungeon_field_cooldown_hint"),
    ]
}

/// The bosses of the bestiary, then those of `floors` that are gone from it.
fn offers<'a>(bosses: &'a [Boss], floors: &'a [String]) -> Vec<Offer<'a>> {
    let mut offers: Vec<_> = bosses.iter().map(Offer::of).collect();
    for name in floors {
        if !offers.iter().any(|boss| boss.name == name) {
            offers.push(Offer {
                name,
                label: missing(name),
                ..Offer::default()
            });
        }
    }
    offers
}

impl<'a> Offer<'a> {
    fn of(boss: &'a Boss) -> Self {
        let mut label = format!(
            "{} {} · {} · {}",
            without_custom_emoji(&boss.emoji),
            boss.name,
            level_label(boss.level),
            text_with("eco_dungeon_boss_hp", &[("hp", &number(boss.health))]),
        );
        if !boss.enabled {
            label.push_str(" · ");
            label.push_str(&text("eco_dungeon_boss_exclusive"));
        }
        Self {
            name: &boss.name,
            label: label.trim().to_owned(),
            level: boss.level,
            health: boss.health,
            xp: boss.xp_reward,
            coins: boss.coin_reward,
        }
    }
}
