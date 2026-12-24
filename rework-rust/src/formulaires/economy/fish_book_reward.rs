//! `PUT /api/dashboard/guilds/{guild_id}/economy/fish/rewards/{tier}`: what a
//! tier of the fishing book gives (`guild::economy::fish_book_rewards::write`).
use runique::prelude::*;

use super::{Number, bring_back, start_numbers};
use crate::{
    common::format::is_discord_id,
    entities::rpg_fish_book_reward,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

const NUMBERS: [Number; 3] = [
    ("coin_reward", 0, 1_000_000, 0),
    ("xp_reward", 0, 1_000_000, 0),
    ("clan_points", 0, 100_000, 0),
];

#[form(
    schema = rpg_fish_book_reward,
    fields = [coin_reward, xp_reward, clan_points, item_name, role_id, title_id]
)]
pub struct FishBookReward;

impl FishBookReward {
    pub const NAME: &'static str = "reward";
}

#[async_trait]
impl RuniqueForm for FishBookReward {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        start_numbers(form, &NUMBERS);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        bring_back(self, name, &NUMBERS);
        if name == "role_id" && !is_discord_id(self.form.fields()[name].value()) {
            self.add_value(name, "");
        }
        true
    }
}
