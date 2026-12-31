//! An item put in the bag of a player: `/economy/players/{user_id}/items`, and
//! `POST /api/dashboard/guilds/{guild_id}/economy/players/{user_id}/inventory`
//! (`guild::economy::player_changes::give`). It adds to what the player holds: the route
//! writes it.
use runique::prelude::{serde_json::Value, *};

use crate::formulaires::{BotRefusal, bad_request};
use base_web::response::Failure;
use base_writing::sent_values::number;
use entities_games::rpg_inventory_item;
use form_shared::page_form::{
    Field, PageForm,
    Sent::{Number, Words},
    describe,
};

/// The most copies given at once.
const MOST_GIVEN: i32 = 999;

#[form(schema = rpg_inventory_item, fields = [item_id, quantity])]
pub struct GivenItem;

impl PageForm for GivenItem {
    const NAME: &'static str = "item_gift";
    const FIELDS: &'static [Field] = &[("itemId", Words), ("quantity", Number)];
}

impl RuniqueForm for GivenItem {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

impl GivenItem {
    pub fn item_in(sent: &Value) -> Result<&str, Failure> {
        let id = sent.get("itemId").and_then(Value::as_str);
        id.filter(|id| !id.is_empty())
            .ok_or_else(|| bad_request("api.game_item_missing"))
    }

    /// How many are given, one when it isn't said.
    pub fn quantity_in(sent: &Value) -> Result<i32, BotRefusal> {
        let quantity = match sent.get("quantity").filter(|sent| !sent.is_null()) {
            None => Some(1.0),
            sent => number(sent),
        };
        let quantity = quantity.filter(|quantity| {
            quantity.fract() == 0.0 && (1.0..=f64::from(MOST_GIVEN)).contains(quantity)
        });
        quantity.map(|quantity| quantity as i32).ok_or_else(|| {
            let most = MOST_GIVEN.to_string();
            BotRefusal::of("x5_rpgplayeradm_quantity_range", &[("max", most.as_str())])
        })
    }
}
