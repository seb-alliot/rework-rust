//! A species that bites: `/rpg/fish/save`, and
//! `POST /api/dashboard/guilds/{guild_id}/economy/fish`
//! (`guild::economy::fish_changes::save_fish`).
use runique::prelude::{serde_json::Value, *};

use crate::formulaires::{BotRefusal, general::role_playing::KEPT};
use base::common::web::sent_values::{clamped, length, text};
use entities_games::rpg_fish::{self, ActiveModel};
use form_shared::page_form::{
    Field, PageForm,
    Sent::{Json, Number, Toggle, Words},
    describe,
};

const LONGEST_NAME: usize = 40;
const USUAL_EMOJI: &str = "🐟";
const RARITIES: [&str; 5] = ["COMMON", "UNCOMMON", "RARE", "EPIC", "LEGENDARY"];
const HIGHEST_VALUE: i32 = 100_000;
const MOST_XP: i32 = 10_000;

#[form(schema = rpg_fish, fields = [name, rarity, emoji, value, xp, enabled])]
pub struct Fish;

impl PageForm for Fish {
    const NAME: &'static str = "fish_details";
    const FIELDS: &'static [Field] = &[
        (KEPT, Json),
        ("emoji", Words),
        ("name", Words),
        ("rarity", Words),
        ("value", Number),
        ("xp", Number),
        ("enabled", Toggle),
    ];
}

impl RuniqueForm for Fish {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

impl Fish {
    /// What `sent` says of a species.
    pub fn read(sent: &Value) -> Result<ActiveModel, BotRefusal> {
        let name = text(sent.get("name"));
        if name.is_empty() {
            return Err(BotRefusal::of("x5_fish_name_required", &[]));
        }
        if length(name) > LONGEST_NAME {
            let most = LONGEST_NAME.to_string();
            return Err(BotRefusal::of(
                "x5_fish_name_too_long",
                &[("max", most.as_str())],
            ));
        }
        // The first one, for a species that tells none.
        let rarity = sent
            .get("rarity")
            .map_or(RARITIES[0], |rarity| rarity.as_str().unwrap_or_default());
        if !RARITIES.contains(&rarity) {
            let known = RARITIES.join(", ");
            return Err(BotRefusal::of(
                "x5_fish_rarity_unknown",
                &[("values", known.as_str())],
            ));
        }
        let emoji = Some(text(sent.get("emoji"))).filter(|emoji| !emoji.is_empty());
        Ok(ActiveModel {
            name: Set(name.to_string()),
            emoji: Set(emoji.unwrap_or(USUAL_EMOJI).to_string()),
            rarity: Set(rarity.to_string()),
            value: Set(clamped(sent.get("value"), 0..=HIGHEST_VALUE, 5)),
            xp: Set(clamped(sent.get("xp"), 0..=MOST_XP, 5)),
            enabled: Set(sent.get("enabled") != Some(&Value::Bool(false))),
            ..Default::default()
        })
    }
}
