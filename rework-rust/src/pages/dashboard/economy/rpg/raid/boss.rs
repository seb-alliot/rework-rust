//! The bosses a raid is drawn from, and the form of one.
use std::{borrow::Cow, collections::HashMap};

use runique::prelude::*;

use super::{Boss, Spell};
use crate::{Known, figures::Figure, kept::id_kept};
use tools::{
    discord::{
        discord_text::{Piece, pieces},
        emojis::Emojis,
    },
    writing::translated_texts::{number, text, text_with},
};

/// The bot's own limit.
const STAT: (i64, i64) = (1, 1_000_000);
/// The spells of the game, which the bot names in French only.
const GAME_SPELLS: [&str; 8] = [
    "crushing_blow",
    "armor_breaker",
    "devouring_maw",
    "stone_carapace",
    "terrifying_roar",
    "burning_scales",
    "frenzy",
    "last_breath",
];

#[derive(Serialize)]
pub struct Card<'a> {
    emoji: Vec<Piece>,
    name: &'a str,
    level: String,
    description: &'a str,
    is_on: bool,
    /// Its icon, and its value.
    stats: [(&'static str, String); 3],
    spells: Vec<Line<'a>>,
    edit: String,
    delete: String,
    question: String,
}

#[derive(Serialize)]
struct Line<'a> {
    icon: &'static str,
    name: Cow<'a, str>,
}

#[derive(Serialize)]
pub struct Form<'a> {
    title: String,
    saves: String,
    kept: String,
    name: &'a str,
    emoji: &'a str,
    description: &'a str,
    figures: [Figure; 4],
    /// Those it has first: of two that are ready, the first one is cast.
    spells: Vec<Offer<'a>>,
    is_on: bool,
    emojis: Emojis,
}

#[derive(Serialize)]
struct Offer<'a> {
    id: &'a str,
    icon: &'static str,
    name: Cow<'a, str>,
    /// When it only comes at the end of the fight.
    phase: Option<String>,
    description: Cow<'a, str>,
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

/// The `part` of a spell in the language of the page; `saved` for one that isn't the game's.
fn spell_text<'a>(spell: &Spell, part: &str, saved: &'a str) -> Cow<'a, str> {
    if GAME_SPELLS.contains(&spell.id.as_str()) {
        text(&format!("eco_raid_spell_{}_{part}", spell.id)).into()
    } else {
        saved.into()
    }
}

impl<'a> Card<'a> {
    pub(super) fn of(boss: &'a Boss, known: &Known) -> Self {
        Self {
            emoji: pieces(&boss.emoji),
            name: &boss.name,
            level: format!("{} {}", text("eco_rpg_level"), boss.level),
            description: &boss.description,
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
                    name: spell_text(spell, "name", &spell.name),
                })
                .collect(),
            edit: format!("{}?edit={}", known.address, boss.id),
            delete: format!("{}/bosses/{}/delete", known.home, boss.id),
            question: text_with("eco_raid_delete_confirm", &[("name", &boss.name)]),
        }
    }
}

impl<'a> Form<'a> {
    /// The one the address asks for.
    pub(super) fn asked(bosses: &'a [Boss], spells: &'a [Spell], known: &Known) -> Option<Self> {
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
            saves: format!("{}/bosses/save", known.home),
            kept: id_kept(edited.map(|boss| boss.id.as_str())),
            name: edited.map_or("", |boss| &boss.name),
            emoji: edited.map_or("🐲", |boss| &boss.emoji),
            description: edited.map_or("", |boss| &boss.description),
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
fn offers<'a>(picked: &[Spell], spells: &'a [Spell]) -> Vec<Offer<'a>> {
    let ids = picked.iter().map(|spell| spell.id.as_str());
    let ranks: HashMap<_, _> = ids.zip(0_usize..).collect();
    let rank = |spell: &Spell| ranks.get(spell.id.as_str()).copied();
    let mut spells: Vec<&Spell> = spells.iter().collect();
    spells.sort_by_key(|spell| rank(spell).unwrap_or(usize::MAX));
    spells
        .into_iter()
        .map(|spell| Offer {
            id: &spell.id,
            icon: icon(&spell.icon),
            name: spell_text(spell, "name", &spell.name),
            phase: spell.trigger_below_health.map(|health| {
                let percent = (health * 100.0).round() as i64;
                text_with("eco_raid_spell_phase", &[("percent", &percent.to_string())])
            }),
            description: spell_text(spell, "desc", &spell.description),
            wait: text_with(
                "eco_raid_spell_cooldown",
                &[("turns", &spell.cooldown_turns.to_string())],
            ),
            is_picked: rank(spell).is_some(),
        })
        .collect()
}
