//! `POST /dashboard/{guild_id}/staff-management/discipline`: what the warnings of the
//! staff lead to (`guild::staff::settings`).
use runique::prelude::*;

use entities_servers::guild;
use form_shared::{
    leave_labels_to_page,
    sent_columns::{as_typed, make_whole},
    sent_in_camel_case,
    settings_parts::{field_text, toggle},
};

const MODE: &str = "action_mode";
const WARNINGS: [&str; 2] = ["warns_to_demote", "warns_to_blacklist"];

#[form(
    schema = guild,
    fields = [
        action_mode, warns_to_demote, warns_to_blacklist, demote_remove_all_roles,
        blacklist_permanent_by_default
    ]
)]
pub struct DisciplineSettings;

impl DisciplineSettings {
    /// The server of the address: its own row, even inside a network.
    pub const NAME: &'static str = "guild";
    pub const BOXES: [&'static str; 2] =
        ["demote_remove_all_roles", "blacklist_permanent_by_default"];
    /// The mode of a server that chose none.
    pub const USUAL_MODE: &'static str = "MANUAL";

    /// Brings its numbers back to whole ones. After `request.form`.
    pub fn with_whole_numbers(&mut self) {
        make_whole(self.forms_mut(), &WARNINGS);
    }
}

#[async_trait]
impl RuniqueForm for DisciplineSettings {
    fn customize(form: &mut Forms) {
        as_typed(form, &[MODE]);
        for name in WARNINGS {
            form.field_required(name, false);
        }
        for name in Self::BOXES {
            toggle(form, name);
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if field_text(self.forms(), name).is_empty() {
            if name == MODE {
                self.add_value(name, Self::USUAL_MODE);
            } else if WARNINGS.contains(&name) {
                // Without a number, none is asked for.
                self.add_value(name, "0");
            }
        }
        true
    }
}
