//! `POST /api/dashboard/guilds/{guild_id}/giveaways/config/presets` and
//! `PUT /api/dashboard/guilds/{guild_id}/giveaways/config/presets/{preset_id}`:
//! the settings of the draws, kept under a name
//! (`guild::giveaways::saved_settings::add`,
//! `guild::giveaways::saved_settings::change`). The handler sorts out
//! `settings`, and gives them with `add_value`.
use runique::{prelude::*, translation::t};

use crate::{
    common::sent_values::length,
    entities::giveaway_config_preset,
    formulaires::shared::{leave_labels_to_page, refuse},
};

const LONGEST_NAME: usize = 80;
const NAME_INVALID: &str = "api.giveaway_saved_settings_name_invalid";

#[form(schema = giveaway_config_preset, fields = [name])]
pub struct SavedConfiguration;

impl SavedConfiguration {
    /// `{preset_id}` of the address names the row to change.
    pub const NAME: &'static str = "preset";
}

#[async_trait]
impl RuniqueForm for SavedConfiguration {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        if let Some(field) = form.field_mut("name") {
            field.set_required(true, Some(&t(NAME_INVALID)));
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name != "name" {
            return true;
        }
        let sent = self.cleaned::<String>(name).unwrap_or_default();
        length(&sent) <= LONGEST_NAME || refuse(self.forms_mut(), name, NAME_INVALID)
    }
}
