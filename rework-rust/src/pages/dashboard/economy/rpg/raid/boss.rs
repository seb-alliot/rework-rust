//! The bosses a raid is drawn from, and the form of one.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{Boss, Spell};
use crate::pages::dashboard::{
    economy::rpg::{Known, figures::Figure},
    shared::{
        discord_text::{Piece, pieces},
        emojis::Emojis,
        translated_texts::{number, text, text_with},
    },
};

/// The bot's own limit.
const STAT: (i64, i64) = (1, 1_000_000);

#[derive(Serialize)]
pub struct Card {
    emoji: Vec<Piece>,
    name: String,
    level: String,
    description: String,
    is_on: bool,
    /// Its icon, and its value.
    stats: [(&'static str, String); 3],
    spells: Vec<Line>,
    edit: String,
    delete: String,
    question: String,
}

#[derive(Serialize)]
struct Line {
    icon: &'static str,
    name: String,
}

#[derive(Serialize)]
pub struct Form {
    title: String,
    writes: String,
    kept: String,
    name: String,
    emoji: String,
    description: String,
    figures: [Figure; 4],
    /// Those it has first: of two that are ready, the first one is cast.
    spells: Vec<Offer>,
    is_on: bool,
    emojis: Emojis,
}

#[derive(Serialize)]
struct Offer {
    id: String,
    icon: &'static str,
    name: String,
    /// When it only comes at the end of the fight.
    phase: Option<String>,
    description: String,
    wait: String,
    is_picked: bool,
}

/// The bot names the icons of the Svelte dashboard.
fn icon(name: &str) -> &'static str {
    match name {
        "AlertTriangle" => "alert-triangle",
        "Unlock" => "unlock",
        "Heart" => "heart",
        "Pillar" => "shield",
        "Bell" => "bell",
        "Sun" => "sun",
        "Ghost" => "ghost",
        _ => "sparkles",
    }
}

impl Card {
    pub(super) fn of(boss: &Boss, known: &Known) -> Self {
        Self {
            emoji: pieces(&boss.emoji),
            name: boss.name.clone(),
            level: format!("{} {}", text("eco_rpg_level"), boss.level),
            description: boss.description.clone(),
            is_on: boss.enabled,
            stats: [
                ("zap", number(boss.attack)),
                ("shield", number(boss.defense)),
                ("activity", number(boss.speed)),
            ],
            spells: boss
                .spells
                .iter()
                .map(|spell| Line {
                    icon: icon(&spell.icon),
                    name: spell.name.clone(),
                })
                .collect(),
            edit: format!("{}?edit={}", known.address, boss.id),
            delete: format!("DELETE {}/raid/bosses/{}", known.api, boss.id),
            question: text_with("eco_raid_delete_confirm", &[("name", &boss.name)]),
        }
    }
}

impl Form {
    /// The one the address asks for.
    pub(super) fn asked(bosses: &[Boss], spells: &[Spell], known: &Known) -> Option<Self> {
        let asked = known.asked;
        let edited = asked
            .edit
            .as_deref()
            .and_then(|id| bosses.iter().find(|boss| boss.id == id));
        if !known.may_manage || (edited.is_none() && asked.new.is_none()) {
            return None;
        }
        let figure = |name, label, read: fn(&Boss) -> i64, usual| {
            Figure::of(name, label, edited.map_or(usual, read), STAT)
        };
        Some(Self {
            title: edited.map_or_else(
                || text("eco_raid_modal_create"),
                |boss| text_with("eco_raid_modal_edit", &[("name", &boss.name)]),
            ),
            writes: format!("POST {}/raid/bosses", known.api),
            kept: edited
                .map_or_else(|| json!({}), |boss| json!({ "id": boss.id }))
                .to_string(),
            name: edited.map(|boss| boss.name.clone()).unwrap_or_default(),
            emoji: edited.map_or_else(|| "🐲".to_owned(), |boss| boss.emoji.clone()),
            description: edited
                .map(|boss| boss.description.clone())
                .unwrap_or_default(),
            figures: [
                figure("level", "eco_bestiary_level", |boss| boss.level, 20),
                figure("attack", "eco_atk", |boss| boss.attack, 60),
                figure("defense", "eco_def", |boss| boss.defense, 35),
                figure("speed", "eco_spd", |boss| boss.speed, 20),
            ],
            spells: offers(
                edited.map_or(&[][..], |boss| boss.spells.as_slice()),
                spells,
            ),
            is_on: edited.is_none_or(|boss| boss.enabled),
            emojis: Emojis::of(known.visit.guild_id()),
        })
    }
}

/// A spell the bot doesn't offer anymore can't be saved again.
fn offers(picked: &[Spell], spells: &[Spell]) -> Vec<Offer> {
    let rank = |spell: &Spell| picked.iter().position(|one| one.id == spell.id);
    let mut spells: Vec<&Spell> = spells.iter().collect();
    spells.sort_by_key(|spell| rank(spell).unwrap_or(usize::MAX));
    spells
        .into_iter()
        .map(|spell| Offer {
            id: spell.id.clone(),
            icon: icon(&spell.icon),
            name: spell.name.clone(),
            phase: spell.trigger_below_health.map(|health| {
                let percent = (health * 100.0).round() as i64;
                text_with("eco_raid_spell_phase", &[("percent", &percent.to_string())])
            }),
            description: spell.description.clone(),
            wait: text_with(
                "eco_raid_spell_cooldown",
                &[("turns", &spell.cooldown_turns.to_string())],
            ),
            is_picked: rank(spell).is_some(),
        })
        .collect()
}
