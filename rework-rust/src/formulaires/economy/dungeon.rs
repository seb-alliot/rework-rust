//! `POST /api/dashboard/guilds/{guild_id}/economy/dungeons`: a dungeon and what
//! it gives (`guild::economy::dungeon_changes::write`). `bossNames` goes as a
//! JSON list. The refusals are the bot's, in the language of the server: the
//! handler validates the form inside `with_lang`.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use super::{Number, bring_back, start_numbers};
use crate::{
    common::sent_values::length,
    entities::rpg_dungeon,
    formulaires::shared::{leave_labels_to_page, refuse_saying, sent_in_camel_case},
};

const LONGEST_NAME: usize = 50;
const LONGEST_DESCRIPTION: usize = 300;
const MOST_FLOORS: usize = 10;
const NUMBERS: [Number; 7] = [
    ("level_required", 1, 1_000, 1),
    ("energy_cost", 0, 1_000, 40),
    ("cooldown_hours", 0, 720, 24),
    ("completion_coins", 0, 1_000_000, 0),
    ("completion_xp", 0, 1_000_000, 0),
    ("first_clear_coins", 0, 1_000_000, 0),
    ("first_clear_xp", 0, 1_000_000, 0),
];

#[form(
    schema = rpg_dungeon,
    fields = [
        name, description, boss_names, emoji, level_required, energy_cost, cooldown_hours,
        completion_coins, completion_xp, completion_item_name, completion_title_id,
        completion_role_id, first_clear_coins, first_clear_xp, first_clear_item_name,
        first_clear_title_id, first_clear_role_id, enabled
    ]
)]
pub struct Dungeon;

impl Dungeon {
    pub const NAME: &'static str = "dungeon";
}

#[async_trait]
impl RuniqueForm for Dungeon {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        start_numbers(form, &NUMBERS);
        for name in ["name", "description", "emoji"] {
            form.field_required(name, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        bring_back(self, name, &NUMBERS);
        let sent = self.form.fields()[name].value().to_string();
        let (why, most) = match name {
            "name" if sent.is_empty() => ("bot.x5_dungeon_policy_name_required", 0),
            "name" if length(&sent) > LONGEST_NAME => {
                ("bot.x5_dungeon_policy_name_too_long", LONGEST_NAME)
            }
            "description" if length(&sent) > LONGEST_DESCRIPTION => (
                "bot.x5_dungeon_policy_description_too_long",
                LONGEST_DESCRIPTION,
            ),
            "emoji" if sent.is_empty() => {
                self.add_value(name, "🏰");
                return true;
            }
            // The same boss may come back on several floors.
            "boss_names" => {
                let floors = self.cleaned::<Vec<String>>(name).map(|floors| {
                    let bosses = floors.iter().map(|boss| boss.trim().to_string());
                    bosses.collect::<Vec<_>>()
                });
                match floors {
                    None => ("bot.x5_dungeon_policy_floors_invalid", 0),
                    Some(floors) if floors.iter().any(String::is_empty) => {
                        ("bot.x5_dungeon_policy_floor_needs_boss", 0)
                    }
                    Some(floors) if floors.is_empty() => ("bot.x5_dungeon_policy_min_floor", 0),
                    Some(floors) if floors.len() > MOST_FLOORS => {
                        ("bot.x5_dungeon_policy_max_floors", MOST_FLOORS)
                    }
                    Some(floors) => {
                        self.add_value(name, &json!(floors).to_string());
                        return true;
                    }
                }
            }
            _ => return true,
        };
        let why = t(why).replace("{max}", &most.to_string());
        refuse_saying(self.forms_mut(), name, why)
    }
}
