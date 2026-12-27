//! A dungeon in the list.
use std::borrow::Cow;

use runique::prelude::*;

use super::bot_answers::{Dungeon, Floor, Named};
use crate::{
    Known,
    prizes::{Fact, Prize, RoleNames},
};
use tools::{
    discord::discord_text::{Piece, pieces},
    writing::translated_texts::{number, text, text_with},
};

#[derive(Serialize)]
pub(super) struct Card<'a> {
    pub(super) emoji: Vec<Piece>,
    pub(super) name: &'a str,
    pub(super) description: &'a str,
    is_on: bool,
    /// Turns it on or off, once `/on` or `/off` follows.
    switches: String,
    is_broken: bool,
    floors: Vec<Row<'a>>,
    /// What it takes to enter.
    needs: [Fact<'a>; 3],
    chest: Vec<Fact<'a>>,
    first_clear: Vec<Fact<'a>>,
    winner: Option<Holder<'a>>,
    stats: String,
    pub(super) edit: String,
    delete: String,
    question: String,
}

#[derive(Serialize)]
struct Row<'a> {
    emoji: Vec<Piece>,
    name: Cow<'a, str>,
    level: String,
    is_exclusive: bool,
    is_missing: bool,
}

#[derive(Serialize)]
struct Holder<'a> {
    name: &'a str,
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

impl<'a> Card<'a> {
    pub(super) fn of(dungeon: &'a Dungeon, roles: &RoleNames<'a>, known: &Known) -> Self {
        let address = format!("{}/dungeons/{}", known.home, dungeon.id);
        let wait = if dungeon.cooldown_hours > 0 {
            text_with(
                "eco_dungeon_cooldown_value",
                &[("hours", &dungeon.cooldown_hours.to_string())],
            )
        } else {
            text("eco_dungeon_cooldown_none")
        };
        let xp = text("eco_dungeon_rpg_xp");
        let facts = |prize: Prize<'a>, title: &'a Option<Named>| {
            let title = title.as_ref().map(|title| title.name.as_str());
            prize.facts(&xp, title, roles, known)
        };
        Self {
            emoji: pieces(&dungeon.emoji),
            name: &dungeon.name,
            description: &dungeon.description,
            is_on: dungeon.enabled,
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
                name: winner.display_name.as_ref().unwrap_or(&winner.user_id),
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
            switches: address,
        }
    }
}

impl<'a> Row<'a> {
    fn of(floor: &'a Floor) -> Self {
        Self {
            emoji: pieces(floor.emoji.as_deref().unwrap_or_default()),
            name: if floor.found {
                floor.boss_name.as_str().into()
            } else {
                missing(&floor.boss_name).into()
            },
            level: level_label(floor.level.unwrap_or_default()),
            is_exclusive: floor.boss_enabled == Some(false),
            is_missing: !floor.found,
        }
    }
}
