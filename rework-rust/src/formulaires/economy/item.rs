//! `POST /api/dashboard/guilds/{guild_id}/economy/items`: an item of the game
//! (`guild::economy::item_changes::write`).
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{Number, bring_back, start_numbers};
use crate::{
    entities::rpg_item,
    formulaires::shared::{leave_labels_to_page, refuse_saying, sent_as, sent_in_camel_case},
};

const KINDS: [&str; 7] = [
    "WEAPON",
    "ARMOR",
    "ACCESSORY",
    "POTION",
    "MATERIAL",
    "SCROLL",
    "QUEST",
];
const WORN: [&str; 3] = ["WEAPON", "ARMOR", "ACCESSORY"];
const DRUNK: &str = "POTION";
const SCROLL: &str = "SCROLL";
const RARITIES: [&str; 5] = ["COMMON", "UNCOMMON", "RARE", "EPIC", "LEGENDARY"];
/// What a scroll may lay on an item, and the highest step of each.
// Shared: packages/contracts, `RPG_ENCHANTMENTS`.
const ENCHANTMENTS: [&str; 9] = [
    "flame",
    "keen",
    "sunder",
    "vampiric",
    "bulwark",
    "vitality",
    "thorns",
    "warding",
    "swiftness",
];
const HIGHEST_STEP: i32 = 3;

const HIGHEST_BONUS: i32 = 10_000;
/// Only a piece of equipment is worn.
const ON_WORN: [Number; 4] = [
    ("atk_bonus", 0, HIGHEST_BONUS, 0),
    ("def_bonus", 0, HIGHEST_BONUS, 0),
    ("spd_bonus", 0, HIGHEST_BONUS, 0),
    ("hp_bonus", 0, HIGHEST_BONUS, 0),
];
/// Only a potion is drunk. The last three give something in another module.
const ON_DRUNK: [Number; 5] = [
    ("hp_restore", 0, HIGHEST_BONUS, 0),
    ("energy_restore", 0, HIGHEST_BONUS, 0),
    ("level_xp_reward", 0, 1_000_000, 0),
    ("clan_points_reward", 0, 100_000, 0),
    ("raid_assault_bonus", 0, 20, 0),
];

#[form(
    schema = rpg_item,
    fields = [
        name, kind, description, rarity, price, enchant_id, enchant_tier, emoji, level_required,
        purchasable, atk_bonus, def_bonus, spd_bonus, hp_bonus, hp_restore, energy_restore,
        level_xp_reward, clan_points_reward, raid_assault_bonus, black_market_eligible,
        salvageable
    ]
)]
pub struct Item;

impl Item {
    pub const NAME: &'static str = "item";
}

#[async_trait]
impl RuniqueForm for Item {
    fn customize(form: &mut Forms) {
        // A negative price would pay the buyer.
        let why = t("api.item_price_invalid");
        form.field(&NumericField::integer("price").min_i64(0, &why));
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        sent_as(form, "kind", "type");
        start_numbers(form, &ON_WORN);
        start_numbers(form, &ON_DRUNK);
        for (name, why) in [
            ("name", "api.item_fields_missing"),
            ("kind", "api.item_fields_missing"),
            ("price", "api.item_fields_missing"),
            // Discord refuses a menu whose option has no description: the whole
            // shop would stop opening.
            ("description", "api.item_description_missing"),
        ] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t(why)));
            }
        }
        // Left empty, the last three stay as they are.
        for name in ["emoji", "rarity", "level_required", "enchant_tier"] {
            form.field_required(name, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        bring_back(self, name, &ON_WORN);
        bring_back(self, name, &ON_DRUNK);
        let sent = self.form.fields()[name].value().to_string();
        let (known, why): (&[&str], _) = match name {
            "kind" => (&KINDS, "api.item_kind_unknown"),
            "rarity" if !sent.is_empty() => (&RARITIES, "api.item_rarity_unknown"),
            "enchant_id" if !sent.is_empty() => (&ENCHANTMENTS, "api.item_enchantment_unknown"),
            "emoji" if sent.is_empty() => {
                self.add_value(name, "📦");
                return true;
            }
            "level_required" | "enchant_tier" => {
                let (least, most) = if name == "enchant_tier" {
                    (1, HIGHEST_STEP)
                } else {
                    (0, 1_000)
                };
                if let Some(number) = self.cleaned::<i32>(name) {
                    self.add_value(name, &number.clamp(least, most).to_string());
                }
                return true;
            }
            _ => return true,
        };
        if known.contains(&sent.as_str()) {
            return true;
        }
        let why = tf(why, &[sent, known.join(", ")]);
        refuse_saying(self.forms_mut(), name, why)
    }

    /// A value kept on the wrong kind would never count.
    async fn clean(&mut self) -> Result<(), StrMap> {
        let kind = self.cleaned::<String>("kind").unwrap_or_default();
        if !WORN.contains(&kind.as_str()) {
            for (name, ..) in ON_WORN {
                self.add_value(name, "0");
            }
        }
        if kind != DRUNK {
            for (name, ..) in ON_DRUNK {
                self.add_value(name, "0");
            }
        }
        if self.cleaned::<String>("enchant_id").is_none() {
            if kind == SCROLL {
                let why = t("api.item_scroll_empty").into_owned();
                return Err(StrMap::from([("enchant_id".to_string(), why)]));
            }
            self.add_value("enchant_tier", "");
        } else if self.cleaned::<i32>("enchant_tier").is_none() {
            self.add_value("enchant_tier", "1");
        }
        Ok(())
    }
}
