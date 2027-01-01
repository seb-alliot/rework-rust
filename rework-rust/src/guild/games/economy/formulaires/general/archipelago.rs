//! What the page `/dashboard/{guild_id}/archipelago` sends. The limits and the refusals
//! are those of the routes of `guild::economy::archipelago`.
use runique::prelude::serde_json::{Value, json};

use form_shared::{
    page_form::{Sent::Words, page_form},
    settings_parts::{field_text, id_sent},
};

page_form!(
    /// The size of the next seas and the channel of the announcements.
    SeaSettings,
    "sea_settings",
    &[("size", Words), ("channel", Words)],
);

impl SeaSettings {
    pub fn change(&self) -> Value {
        json!({
            "seaSize": field_text(&self.form, "size"),
            "announceChannelId": id_sent(&self.form, "channel"),
        })
    }
}

page_form!(
    /// The doubloons given to a member or taken from them: `way` is `give` or `take`.
    PurseChange,
    "purse_change",
    &[("member", Words), ("amount", Words), ("way", Words)],
);

impl PurseChange {
    pub fn member(&self) -> &str {
        field_text(&self.form, "member")
    }

    /// Below zero to take.
    pub fn amount(&self) -> i64 {
        let amount = field_text(&self.form, "amount").parse().unwrap_or(0);
        if field_text(&self.form, "way") == "take" {
            -amount
        } else {
            amount
        }
    }
}
