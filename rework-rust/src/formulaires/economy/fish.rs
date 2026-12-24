//! `POST /api/dashboard/guilds/{guild_id}/economy/fish`: a fish
//! (`guild::economy::fish_changes::write`). The refusals are the bot's, in the
//! language of the server: the handler validates the form inside `with_lang`.
use runique::{prelude::*, translation::t};

use super::{Number, bring_back, start_numbers};
use crate::{
    common::sent_values::length,
    entities::rpg_fish,
    formulaires::shared::{leave_labels_to_page, refuse, refuse_saying},
};

const LONGEST_NAME: usize = 40;
const RARITIES: [&str; 5] = ["COMMON", "UNCOMMON", "RARE", "EPIC", "LEGENDARY"];
const NUMBERS: [Number; 2] = [("value", 0, 100_000, 5), ("xp", 0, 10_000, 5)];

#[form(schema = rpg_fish, fields = [name, rarity, emoji, value, xp, enabled])]
pub struct Fish;

impl Fish {
    pub const NAME: &'static str = "fish";
}

#[async_trait]
impl RuniqueForm for Fish {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        start_numbers(form, &NUMBERS);
        for name in ["name", "rarity", "emoji"] {
            form.field_required(name, false);
        }
        // The rarity of a fish that tells none.
        if let Some(rarity) = form.field_mut("rarity") {
            rarity.set_value(RARITIES[0]);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        bring_back(self, name, &NUMBERS);
        let sent = self.form.fields()[name].value().to_string();
        match name {
            "name" if sent.is_empty() => {
                refuse(self.forms_mut(), name, "bot.x5_fish_name_required")
            }
            "name" if length(&sent) > LONGEST_NAME => {
                let why = t("bot.x5_fish_name_too_long");
                let why = why.replace("{max}", &LONGEST_NAME.to_string());
                refuse_saying(self.forms_mut(), name, why)
            }
            "rarity" if !RARITIES.contains(&sent.as_str()) => {
                let why = t("bot.x5_fish_rarity_unknown");
                let why = why.replace("{values}", &RARITIES.join(", "));
                refuse_saying(self.forms_mut(), name, why)
            }
            "emoji" if sent.is_empty() => {
                self.add_value(name, "🐟");
                true
            }
            _ => true,
        }
    }
}
