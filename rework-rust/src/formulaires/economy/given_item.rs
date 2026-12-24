//! `POST /api/dashboard/guilds/{guild_id}/economy/players/{user_id}/inventory`:
//! an item given to a player (`guild::economy::player_changes::give`). It adds
//! to what the player holds: the handler writes it, not `save`. The refusals are
//! the bot's, in the language of the server: the handler builds the form inside
//! `with_lang`.
use runique::{prelude::*, translation::t};

use crate::{
    entities::rpg_inventory_item,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

/// The most copies given at once.
const MOST_GIVEN: i64 = 999;

#[form(schema = rpg_inventory_item, fields = [item_id, quantity])]
pub struct GivenItem;

impl GivenItem {
    pub const NAME: &'static str = "given_item";
}

#[async_trait]
impl RuniqueForm for GivenItem {
    fn customize(form: &mut Forms) {
        let why = t("bot.x5_rpgplayeradm_quantity_range").replace("{max}", &MOST_GIVEN.to_string());
        form.field(
            &NumericField::integer("quantity")
                .min_i64(1, &why)
                .max_i64(MOST_GIVEN, &why),
        );
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        if let Some(item) = form.field_mut("item_id") {
            item.set_required(true, Some(&t("api.game_item_missing")));
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == "quantity" && self.cleaned::<i32>(name).is_none() {
            self.add_value(name, "1");
        }
        true
    }
}
