//! A dungeon in the list.
use runique::prelude::*;

use super::bot_answers::{Dungeon, Floor, Named};
use crate::{
    Known,
    prizes::{Fact, Prize},
};
use pages_core::dashboard::shared::{
    discord::discord_text::{Piece, pieces},
    forms::form_choices::Choice,
    writing::translated_texts::{number, text, text_with},
};

#[derive(Serialize)]
pub(super) struct Card {
    pub(super) emoji: Vec<Piece>,
    pub(super) name: String,
    pub(super) description: String,
    is_on: bool,
    /// Turns it on or off, once `/on` or `/off` follows.
    switches: String,
    is_broken: bool,
    floors: Vec<Row>,
    /// What it takes to enter.
    needs: [Fact; 3],
    chest: Vec<Fact>,
    first_clear: Vec<Fact>,
    winner: Option<Holder>,
    stats: String,
    pub(super) edit: String,
    delete: String,
    question: String,
}

#[derive(Serialize)]
struct Row {
    emoji: Vec<Piece>,
    name: String,
    level: String,
    is_exclusive: bool,
    is_missing: bool,
}

#[derive(Serialize)]
struct Holder {
    name: String,
    /// Lets someone else be the first.
    resets: String,
    question: String,
}

pub(super) fn level_label(level: i64) -> String {
    text_with("eco_dungeon_level_short", &[("level", &level.to_string())])
}

pub(super) fn missing(boss: &str) -> String {
    text_with("eco_dungeon_floor_missing", &[("name", boss)])
}

impl Card {
    pub(super) fn of(dungeon: &Dungeon, roles: &[Choice], known: &Known) -> Self {
        let address = format!("{}/dungeons/{}", known.home, dungeon.id);
        let wait = if dungeon.cooldown_hours > 0 {
            text_with(
                "eco_dungeon_cooldown_value",
                &[("hours", &dungeon.cooldown_hours.to_string())],
            )
        } else {
            text("eco_dungeon_cooldown_none")
        };
        let facts = |prize: Prize, title: &Option<Named>| {
            let title = title.as_ref().map(|title| title.name.as_str());
            prize.facts(&text("eco_dungeon_rpg_xp"), title, roles, known)
        };
        Self {
            emoji: pieces(&dungeon.emoji),
            name: dungeon.name.clone(),
            description: dungeon.description.clone(),
            is_on: dungeon.enabled,
            switches: address.clone(),
            is_broken: dungeon.floors.iter().any(|floor| !floor.found),
            floors: dungeon.floors.iter().map(Row::of).collect(),
            needs: [
                Fact::of("lock", level_label(dungeon.level_required)),
                Fact::of("zap", number(dungeon.energy_cost)),
                Fact::of("clock", wait),
            ],
            chest: facts(dungeon.chest(), &dungeon.completion_title),
            first_clear: facts(dungeon.first_clear(), &dungeon.first_clear_title),
            winner: dungeon.first_clear.as_ref().map(|winner| Holder {
                name: winner
                    .display_name
                    .as_ref()
                    .unwrap_or(&winner.user_id)
                    .clone(),
                resets: format!("{address}/forget-first"),
                question: format!(
                    "{}\n\n{}",
                    text("eco_dungeon_first_clear_reset_confirm"),
                    text("eco_dungeon_first_clear_reset_confirm_desc")
                ),
            }),
            stats: text_with(
                "eco_dungeon_stats",
                &[
                    ("runs", &number(dungeon.runs)),
                    ("completions", &number(dungeon.completions)),
                    ("defeats", &number(dungeon.defeats)),
                ],
            ),
            edit: format!("{}?edit={}", known.address, dungeon.id),
            delete: format!("{address}/delete"),
            question: format!(
                "{}\n\n{}",
                text_with("eco_dungeon_delete_confirm", &[("name", &dungeon.name)]),
                text("eco_dungeon_delete_confirm_desc")
            ),
        }
    }
}

impl Row {
    pub(super) fn of(floor: &Floor) -> Self {
        Self {
            emoji: pieces(floor.emoji.as_deref().unwrap_or_default()),
            name: if floor.found {
                floor.boss_name.clone()
            } else {
                missing(&floor.boss_name)
            },
            level: level_label(floor.level.unwrap_or_default()),
            is_exclusive: floor.boss_enabled == Some(false),
            is_missing: !floor.found,
        }
    }
}
