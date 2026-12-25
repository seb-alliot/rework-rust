//! `POST /api/dashboard/guilds/{guild_id}/analytics/views`: a view of the
//! analytics kept under a name (`guild::analytics::saved_views::save`).
use runique::{
    prelude::{serde_json::Value, *},
    translation::t,
};

use base::common::web::sent_values::{cut_text, length};
use entities_measures::analytics_saved_view;
use form_shared::{leave_labels_to_page, refuse};

const LONGEST_NAME: usize = 60;
/// The longest a view is, once written as JSON, in UTF-16 units.
const LONGEST_VIEW: usize = 4000;
const INVALID: &str = "api.saved_view_invalid";

/// `payload` comes as a text of JSON.
#[form(schema = analytics_saved_view, fields = [name, payload, shared])]
pub struct SavedView;

impl SavedView {
    pub const NAME: &'static str = "view";
}

#[async_trait]
impl RuniqueForm for SavedView {
    fn customize(form: &mut Forms) {
        for name in ["name", "payload"] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t(INVALID)));
            }
        }
        form.field_attr("name", "maxlength", &LONGEST_NAME.to_string());
        leave_labels_to_page(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        match name {
            "name" => {
                let sent = self.cleaned::<String>(name).unwrap_or_default();
                self.add_value(name, cut_text(&sent, LONGEST_NAME));
                true
            }
            // An object or a list.
            "payload" => {
                let view = self.cleaned::<Value>(name).unwrap_or_default();
                let is_view = view.is_object() || view.is_array();
                (is_view && length(&view.to_string()) <= LONGEST_VIEW)
                    || refuse(self.forms_mut(), name, INVALID)
            }
            _ => true,
        }
    }
}
