//! `POST /api/dashboard/guilds/{guild_id}/giveaways/templates` and
//! `PUT /api/dashboard/guilds/{guild_id}/giveaways/templates/{template_id}`: a
//! draw kept ready to run again (`guild::giveaways::templates::add`,
//! `guild::giveaways::templates::change`). The handler sorts out `conditions`
//! and `style_overrides`, and gives them with `add_value`.
use runique::{prelude::*, translation::t};

use crate::{
    common::{format::is_discord_id, sent_values::length},
    entities::giveaway_template,
    formulaires::{
        economy::{Number, bring_back, start_numbers},
        shared::{leave_labels_to_page, refuse, sent_in_camel_case},
    },
};

const NAME_INVALID: &str = "api.giveaway_template_name_invalid";
const PRIZE_INVALID: &str = "api.giveaway_template_prize_invalid";
/// The longest a draw may last is a year, in minutes.
const NUMBERS: [Number; 4] = [
    ("winner_count", 1, 20, 1),
    ("duration_minutes", 1, 525_600, 1_440),
    ("rpg_xp", 0, 1_000_000, 0),
    ("rpg_coins", 0, 1_000_000, 0),
];

#[form(
    schema = giveaway_template,
    fields = [
        name, prize, description, winner_count, duration_minutes, channel_id, rpg_xp, rpg_coins,
        rpg_item_id, need_validation, ignore_bonuses, create_discord_event, preset_id
    ]
)]
pub struct GiveawayTemplate;

impl GiveawayTemplate {
    /// `{template_id}` of the address names the row to change.
    pub const NAME: &'static str = "template";
}

#[async_trait]
impl RuniqueForm for GiveawayTemplate {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for (name, why) in [("name", NAME_INVALID), ("prize", PRIZE_INVALID)] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t(why)));
            }
        }
        start_numbers(form, &NUMBERS);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        bring_back(self, name, &NUMBERS);
        let sent = self.form.fields()[name].value().to_string();
        match name {
            "name" if length(&sent) > 80 => refuse(self.forms_mut(), name, NAME_INVALID),
            "prize" if length(&sent) > 200 => refuse(self.forms_mut(), name, PRIZE_INVALID),
            _ => {
                let is_dropped = match name {
                    "description" => length(&sent) > 2_000,
                    "channel_id" => !is_discord_id(&sent),
                    "rpg_item_id" | "preset_id" => length(&sent) > 100,
                    _ => false,
                };
                if is_dropped {
                    self.add_value(name, "");
                }
                true
            }
        }
    }
}
