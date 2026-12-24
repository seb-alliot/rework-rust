//! The form of a dungeon.
use runique::prelude::{serde_json::json, *};

use super::{
    bot_answers::{Answer, Boss, Dungeon},
    cards::{level_label, missing},
};
use crate::{
    Known,
    figures::Figure,
    prizes::{Names, Offered, Prizes},
    titles,
};
use guild_economy::formulaires::MOST_FLOORS;
use pages_core::dashboard::shared::{
    discord::emojis::Emojis,
    forms::form_choices::Choice,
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
pub(super) struct Form {
    title: String,
    saves: String,
    /// Gives one more floor.
    adds: String,
    /// What the form leaves out: a part that is off is sent as nothing.
    kept: String,
    pub(super) name: String,
    pub(super) emoji: String,
    pub(super) description: String,
    figures: [Figure; 3],
    pub(super) floors: Vec<String>,
    most_floors: usize,
    /// `Floors ({count}/10)`: the page's script counts, and sums the next one.
    floors_title: String,
    totals: String,
    pub(super) bosses: Vec<Offer>,
    chest: Prizes,
    has_first_clear: bool,
    pub(super) first_clear: Prizes,
    offered: Offered,
    is_on: bool,
    emojis: Emojis,
}

/// A boss, and what the script sums.
#[derive(Default, Serialize)]
pub(super) struct Offer {
    pub(super) name: String,
    label: String,
    pub(super) level: i64,
    health: i64,
    xp: i64,
    coins: i64,
}

impl Form {
    pub(super) async fn of(
        edited: Option<&Dungeon>,
        answer: &Answer,
        roles: Vec<Choice>,
        known: &Known<'_>,
    ) -> Self {
        let chest = edited.map(Dungeon::chest).unwrap_or_default();
        let first_clear = edited.map(Dungeon::first_clear).unwrap_or_default();
        let titles = titles::saved_titles(known.visit).await;
        let offered = Offered::of(&[&chest, &first_clear], &titles, roles, known).await;
        let xp = || text("eco_dungeon_rpg_xp");
        let mut kept = json!({
            "firstClearCoins": 0,
            "firstClearXp": 0,
            "firstClearItemName": null,
            "firstClearTitleId": null,
            "firstClearRoleId": null,
        });
        if let Some(dungeon) = edited {
            kept["id"] = json!(dungeon.id);
        }
        let floors = edited.map_or_else(Vec::new, |dungeon| dungeon.boss_names.clone());
        let mut bosses: Vec<_> = answer.bosses.iter().map(Offer::of).collect();
        for name in &floors {
            if !bosses.iter().any(|boss| boss.name == *name) {
                bosses.push(Offer {
                    name: name.clone(),
                    label: missing(name),
                    ..Offer::default()
                });
            }
        }
        let most_floors = answer.limits.floors_max.min(MOST_FLOORS);
        Self {
            title: text(if edited.is_some() {
                "eco_dungeon_modal_edit"
            } else {
                "eco_dungeon_modal_new"
            }),
            saves: format!("{}/dungeons/save", known.home),
            adds: known.adds("dungeons", edited.map(|dungeon| dungeon.id.as_str())),
            kept: kept.to_string(),
            name: edited
                .map(|dungeon| dungeon.name.clone())
                .unwrap_or_default(),
            emoji: edited.map_or_else(|| "🏰".to_owned(), |dungeon| dungeon.emoji.clone()),
            description: edited
                .map(|dungeon| dungeon.description.clone())
                .unwrap_or_default(),
            figures: [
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
            ],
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
            bosses,
            chest: Prizes::of(&chest, &CHEST, xp(), known),
            has_first_clear: !first_clear.is_empty(),
            first_clear: Prizes::of(&first_clear, &FIRST_CLEAR, xp(), known),
            offered,
            is_on: edited.is_none_or(|dungeon| dungeon.enabled),
            emojis: Emojis::of(known.visit.guild_id()),
        }
    }
}

impl Offer {
    pub(super) fn of(boss: &Boss) -> Self {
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
            name: boss.name.clone(),
            label: label.trim().to_owned(),
            level: boss.level,
            health: boss.health,
            xp: boss.xp_reward,
            coins: boss.coin_reward,
        }
    }
}
