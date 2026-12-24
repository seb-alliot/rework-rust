//! `POST /dashboard/{guild_id}/forms/panels`: a Discord message that says which
//! positions are open, new or changed. The bot publishes it.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::{
    entities::recruitment_panel,
    formulaires::shared::{leave_labels_to_page, once_each},
};

const TITLE: &str = "title";
const CHANNEL: &str = "channel_id";
/// The forms it lists, picked in a list: no field picks several values for an
/// array column.
const FORMS: &str = "forms";
const LONGEST_TITLE: u32 = 100;

// Drawn by the page: there is a dialog for each message.
#[form(schema = recruitment_panel, fields = [title, channel_id])]
pub struct StatusPanel;

impl StatusPanel {
    /// Not `panel`: `{panel_id}` would be taken for the row to change.
    pub const NAME: &'static str = "status_panel";

    /// Gives the list its choices, `forms` as `(id, name)`.
    pub fn offer(&mut self, forms: Vec<(String, String)>) {
        self.forms_mut().field_choices(FORMS, "", forms);
    }

    /// What the bot is sent.
    pub fn body(&self) -> Value {
        json!({
            "title": self.cleaned::<String>(TITLE),
            "channelId": self.cleaned::<String>(CHANNEL).unwrap_or_default(),
            "formIds": once_each(self.cleaned_enums::<String>(FORMS)),
        })
    }
}

impl RuniqueForm for StatusPanel {
    fn customize(form: &mut Forms) {
        form.field(&TextField::plaintext(TITLE).max_length(LONGEST_TITLE, ""));
        form.field_required(TITLE, true);
        // Without one, the bot says that it doesn't exist.
        form.field_required(CHANNEL, false);
        form.field(&ChoiceField::new(FORMS).multiple());
        leave_labels_to_page(form);
    }
}
