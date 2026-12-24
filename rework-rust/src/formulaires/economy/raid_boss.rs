//! `POST /api/dashboard/guilds/{guild_id}/economy/raid/bosses`: a boss of the
//! raids (`guild::economy::raid_boss_changes::write`). The handler picks the
//! `spells` among those of the game, and gives them with `add_value`.
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{Number, bring_back, start_numbers};
use crate::{
    common::sent_values::{cut, length},
    entities::rpg_raid_boss,
    formulaires::shared::{leave_labels_to_page, refuse_saying},
};

const LONGEST_NAME: usize = 60;
const LONGEST_DESCRIPTION: usize = 400;
/// As far as the players climb: nothing stops them.
const HIGHEST: i32 = 1_000_000;
const NUMBERS: [Number; 4] = [
    ("level", 1, HIGHEST, 20),
    ("attack", 1, HIGHEST, 60),
    ("defense", 1, HIGHEST, 35),
    ("speed", 1, HIGHEST, 20),
];

#[form(
    schema = rpg_raid_boss,
    fields = [name, description, emoji, level, attack, defense, speed, enabled]
)]
pub struct RaidBoss;

impl RaidBoss {
    pub const NAME: &'static str = "boss";
}

#[async_trait]
impl RuniqueForm for RaidBoss {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        start_numbers(form, &NUMBERS);
        for (name, why) in [
            ("name", "api.raid_boss_name_missing"),
            ("description", "api.raid_boss_description_missing"),
        ] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t(why)));
            }
        }
        form.field_required("emoji", false);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        bring_back(self, name, &NUMBERS);
        let sent = self.form.fields()[name].value().to_string();
        match name {
            "name" if length(&sent) > LONGEST_NAME => {
                let why = tf("api.raid_boss_name_too_long", &[LONGEST_NAME]);
                return refuse_saying(self.forms_mut(), name, why);
            }
            "description" => {
                self.add_value(name, cut(&sent, LONGEST_DESCRIPTION));
            }
            "emoji" if sent.is_empty() => {
                self.add_value(name, "🐲");
            }
            _ => {}
        }
        true
    }
}
