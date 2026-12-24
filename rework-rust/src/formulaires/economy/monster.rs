//! `POST /api/dashboard/guilds/{guild_id}/economy/monsters`: a monster of the
//! bestiary (`guild::economy::monster_changes::write`). The handler reads
//! `drops`, and gives them with `add_value`.
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{Number, bring_back, start_numbers};
use crate::{
    common::{
        format::is_discord_id,
        sent_values::{cut, length},
    },
    entities::rpg_monster,
    formulaires::shared::{leave_labels_to_page, refuse_saying, sent_in_camel_case},
};

const LONGEST_NAME: usize = 60;
const LONGEST_DESCRIPTION: usize = 400;
/// As far as the players climb: nothing stops them.
const HIGHEST: i32 = 1_000_000;
const MOST_CLAN_POINTS: i32 = 100_000;
const NUMBERS: [Number; 12] = [
    ("level", 1, HIGHEST, 1),
    ("health", 1, 1_000_000_000, 50),
    ("attack", 0, HIGHEST, 8),
    ("defense", 0, HIGHEST, 5),
    ("speed", 0, HIGHEST, 5),
    ("xp_reward", 0, HIGHEST, 20),
    ("coin_reward", 0, HIGHEST, 10),
    ("clan_points", 0, MOST_CLAN_POINTS, 0),
    ("first_kill_coin_reward", 0, HIGHEST, 0),
    ("first_kill_xp_reward", 0, HIGHEST, 0),
    ("first_kill_clan_points", 0, MOST_CLAN_POINTS, 0),
    // Without a wait, a boss would be fought over and over.
    ("boss_respawn_hours", 1, 720, 1),
];

#[form(
    schema = rpg_monster,
    fields = [
        name, description, emoji, level, health, attack, defense, speed, xp_reward, coin_reward,
        is_boss, boss_respawn_hours, clan_points, win_title_id, first_kill_coin_reward,
        first_kill_xp_reward, first_kill_clan_points, first_kill_item_name, first_kill_role_id,
        first_kill_title_id, enabled
    ]
)]
pub struct Monster;

impl Monster {
    pub const NAME: &'static str = "monster";
}

#[async_trait]
impl RuniqueForm for Monster {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        start_numbers(form, &NUMBERS);
        for (name, why) in [
            ("name", "api.monster_name_missing"),
            ("description", "api.monster_description_missing"),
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
                let why = tf("api.monster_name_too_long", &[LONGEST_NAME]);
                return refuse_saying(self.forms_mut(), name, why);
            }
            "description" => {
                self.add_value(name, cut(&sent, LONGEST_DESCRIPTION));
            }
            "emoji" if sent.is_empty() => {
                self.add_value(name, "👹");
            }
            "first_kill_role_id" if !is_discord_id(&sent) => {
                self.add_value(name, "");
            }
            _ => {}
        }
        true
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        if self.cleaned::<bool>("is_boss") != Some(true) {
            self.add_value("boss_respawn_hours", "");
        }
        Ok(())
    }
}
