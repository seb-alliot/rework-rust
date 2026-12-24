//! How often each monster shows up, and what to change.
use runique::prelude::*;

use super::bot_answers::{Answer, Fights};
use crate::Known;
use page_difficulties::{Difficulties, Effect, Level, Scale, level};
use pages_core::dashboard::shared::writing::translated_texts::{number, text, text_with};

/// How much of a level the weakest creatures get, in percent, and the level from
/// which they get it all (`rpgDifficultyPolicy.ts`).
pub(super) const LEAST_WEIGHT: i64 = 45;

pub(super) const FULL_WEIGHT_AT: i64 = 20;

#[derive(Serialize)]
pub(super) struct ScaleOf {
    label: String,
    difficulty: Difficulties,
}

/// How hard the bosses and the monsters are, each on their own.
pub(super) fn scales(answer: &Answer, known: &Known) -> Vec<ScaleOf> {
    let config = known.config;
    let days = answer.battle_stats_days;
    [
        (
            "boss",
            "eco_bestiary_filter_boss",
            &config.boss_difficulty,
            &answer.recommendations.boss,
            &answer.samples.boss,
        ),
        (
            "monster",
            "eco_bestiary_filter_monster",
            &config.monster_difficulty,
            &answer.recommendations.monster,
            &answer.samples.monster,
        ),
    ]
    .into_iter()
    .map(|(scope, label, saved, advised, fights)| {
        let label = text(label);
        let is_boss = scope == "boss";
        let scale = Scale {
            address: format!("{}/monsters/difficulty/{scope}", known.home),
            saved,
            advised: advised.as_deref(),
            advice: advice(advised.as_deref(), saved, fights, days),
        };
        let difficulty = Difficulties::of(scale, |level| Effect {
            effect: text(level.description),
            changes: changes(level, is_boss),
            question: text_with(
                "eco_bestiary_difficulty_confirm_title",
                &[
                    ("scope", &label.to_lowercase()),
                    ("difficulty", &text(level.name).to_lowercase()),
                ],
            ),
        });
        ScaleOf { label, difficulty }
    })
    .collect()
}

/// What the fights say of the level; the bot has no advice after too few.
fn advice(advised: Option<&str>, saved: &str, fights: &Fights, days: i64) -> String {
    let days = days.to_string();
    let Some(advised) = advised else {
        return text_with("eco_difficulty_advice_none", &[("days", &days)]);
    };
    let rate = fights.win_rate().unwrap_or(0).to_string();
    let battles = number(fights.battles);
    let values = [
        ("rate", rate.as_str()),
        ("battles", battles.as_str()),
        ("days", days.as_str()),
    ];
    if advised == level(saved).id {
        return text_with("eco_difficulty_advice_ok", &values);
    }
    let name = text(level(advised).name).to_lowercase();
    text_with("eco_difficulty_advice", &values).replace("{difficulty}", &name)
}

pub(super) fn changes(level: &Level, is_boss: bool) -> Vec<String> {
    let mut changes = vec![
        ("eco_bestiary_difficulty_stat_health", level.health),
        ("eco_bestiary_difficulty_stat_attack", level.attack),
        ("eco_bestiary_difficulty_stat_defense", level.defense),
        ("eco_bestiary_difficulty_stat_rewards", level.xp),
        ("eco_bestiary_difficulty_stat_drops", level.loot),
    ];
    if is_boss {
        changes.push(("eco_bestiary_difficulty_stat_respawn", level.respawn));
    }
    if changes.iter().all(|(_, change)| *change == 0) {
        return vec![text("eco_difficulty_untouched_stats")];
    }
    changes
        .into_iter()
        .map(|(name, change)| {
            let written = match change {
                0 => "=".to_owned(),
                change => format!("{change:+} %"),
            };
            format!("{} {written}", text(name))
        })
        .collect()
}
