//! `POST /dashboard/{guild_id}/staff-management/places`: the roles and the channels of
//! the staff (`guild::staff::settings`).
use runique::prelude::*;

use entities_servers::guild;
use form_shared::{
    leave_labels_to_page, sent_columns::as_typed, sent_in_camel_case, settings_parts::field_text,
};

#[form(
    schema = guild,
    fields = [
        base_staff_role_id, test_staff_role_id, former_staff_role_id,
        staff_announcement_channel_id, meeting_announcement_channel_id, meeting_voice_channel_id
    ]
)]
pub struct StaffPlaces;

impl StaffPlaces {
    /// The server of the address: its own row, even inside a network.
    pub const NAME: &'static str = "guild";

    /// A role, a channel or a member, alone or in a mention; none for anything
    /// without a digit.
    pub fn id_in(sent: &str) -> Option<String> {
        let id: String = sent.chars().filter(char::is_ascii_digit).collect();
        (!id.is_empty()).then_some(id)
    }
}

#[async_trait]
impl RuniqueForm for StaffPlaces {
    fn customize(form: &mut Forms) {
        as_typed(form, <Self as ModelForm>::fields().unwrap_or_default());
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name.ends_with("_id") {
            let id = Self::id_in(field_text(self.forms(), name)).unwrap_or_default();
            self.add_value(name, &id);
        }
        true
    }
}
