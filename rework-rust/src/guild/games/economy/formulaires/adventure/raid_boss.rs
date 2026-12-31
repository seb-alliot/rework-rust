//! A boss a raid may draw: `/rpg/bosses/save`, and
//! `POST /api/dashboard/guilds/{guild_id}/economy/raid/bosses`
//! (`guild::economy::raid_boss_changes::save_boss`).
use std::ops::RangeInclusive;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::tf,
};

use super::raid_spells::{RaidSpell, SPELLS};
use crate::formulaires::{bad_request, general::role_playing::KEPT};
use base_web::response::Failure;
use base_writing::sent_values::{clamped, cut_text, length, text};
use entities_games::rpg_raid_boss::{self, ActiveModel};
use form_shared::page_form::{
    Field, PageForm,
    Sent::{Json, Number, Several, Toggle, Words},
    describe,
};

const LONGEST_NAME: usize = 60;
const LONGEST_DESCRIPTION: usize = 400;
const MOST_SPELLS: usize = 6;
const USUAL_EMOJI: &str = "🐲";
/// As far as the players climb: nothing stops them.
const LEVEL: RangeInclusive<i32> = 1..=1_000_000;
const STATISTIC: RangeInclusive<i32> = 1..=1_000_000;

#[form(
    schema = rpg_raid_boss,
    fields = [
        name, description, emoji, level, attack, defense, speed, enabled
    ]
)]
pub struct RaidBoss;

impl PageForm for RaidBoss {
    const NAME: &'static str = "raid_boss_details";
    const FIELDS: &'static [Field] = &[
        (KEPT, Json),
        ("emoji", Words),
        ("name", Words),
        ("description", Words),
        ("level", Number),
        ("attack", Number),
        ("defense", Number),
        ("speed", Number),
        ("enabled", Toggle),
        // In the order of the page.
        ("spellIds", Several),
    ];
}

impl RuniqueForm for RaidBoss {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

impl RaidBoss {
    /// What `sent` says of a boss.
    pub fn read(sent: &Value) -> Result<ActiveModel, Failure> {
        let field = |name: &str| sent.get(name);
        let name = text(field("name"));
        if name.is_empty() {
            return Err(bad_request("api.raid_boss_name_missing"));
        }
        if length(name) > LONGEST_NAME {
            return Err(Failure::wrong_saying(&tf(
                "api.raid_boss_name_too_long",
                &[LONGEST_NAME],
            )));
        }
        let description = cut_text(text(field("description")), LONGEST_DESCRIPTION);
        if description.is_empty() {
            return Err(bad_request("api.raid_boss_description_missing"));
        }
        let emoji = Some(text(field("emoji"))).filter(|emoji| !emoji.is_empty());
        let number = |name, limits, usual| Set(clamped(field(name), limits, usual));
        Ok(ActiveModel {
            name: Set(name.to_string()),
            description: Set(description.to_string()),
            emoji: Set(emoji.unwrap_or(USUAL_EMOJI).to_string()),
            level: number("level", LEVEL, 20),
            attack: number("attack", STATISTIC, 60),
            defense: number("defense", STATISTIC, 35),
            speed: number("speed", STATISTIC, 20),
            spells: Set(json!(sent_spells(field("spellIds"))?)),
            enabled: Set(field("enabled") != Some(&Value::Bool(false))),
            ..Default::default()
        })
    }
}

/// The spells `ids` names, whole.
pub(crate) fn spells_named(ids: &[&str]) -> Vec<&'static RaidSpell<&'static str>> {
    ids.iter().filter_map(|id| spell_named(id)).collect()
}

fn spell_named(id: &str) -> Option<&'static RaidSpell<&'static str>> {
    SPELLS.iter().find(|spell| spell.id == id)
}

/// The spells sent for a boss, each once. They are chosen among those of the
/// game: one written by hand could strike as hard as it likes.
fn sent_spells(sent: Option<&Value>) -> Result<Vec<&'static RaidSpell<&'static str>>, Failure> {
    let Some(sent) = sent else {
        return Ok(Vec::new());
    };
    let sent = sent
        .as_array()
        .ok_or_else(|| bad_request("api.raid_spells_invalid"))?;
    if sent.len() > MOST_SPELLS {
        return Err(Failure::wrong_saying(&tf(
            "api.raid_too_many_spells",
            &[MOST_SPELLS],
        )));
    }
    let ids: Vec<&str> = sent.iter().map(|id| text(Some(id))).collect();
    let mut spells = Vec::with_capacity(ids.len());
    for (place, id) in ids.iter().enumerate() {
        let Some(spell) = spell_named(id) else {
            let id = if id.is_empty() { "?" } else { *id };
            return Err(Failure::wrong_saying(&tf("api.raid_spell_unknown", &[id])));
        };
        if ids[..place].contains(id) {
            return Err(Failure::wrong_saying(&tf(
                "api.raid_spell_twice",
                &[spell.name],
            )));
        }
        spells.push(spell);
    }
    Ok(spells)
}
