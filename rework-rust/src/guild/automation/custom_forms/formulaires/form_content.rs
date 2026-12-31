//! `POST /dashboard/{guild_id}/forms/builder/{form}`: the questions of a form, its
//! sections and its look, as they are under edit. The questions are a tree, which
//! `form_builder/builder.js` keeps and writes as JSON.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use entities_questionnaires::custom_form;
use form_shared::leave_labels_to_page;

const NAME_OF_FORM: &str = "name";
const DESCRIPTION: &str = "description";
const CSS: &str = "custom_css";

#[form(schema = custom_form, fields = [name, description, structure, theme, custom_css])]
pub struct FormContent;

impl FormContent {
    /// Not `form`: `{form_id}` would be taken for the row to change.
    pub const NAME: &'static str = "form_content";

    /// What the bot is sent. It cleans the look, served on public pages.
    pub fn body(&self) -> Value {
        json!({
            "name": self.text(NAME_OF_FORM).unwrap_or_default(),
            "description": self.text(DESCRIPTION).unwrap_or_default(),
            "structure": self.cleaned::<Value>("structure"),
            "theme": self.cleaned::<Value>("theme").filter(Value::is_object),
            "customCss": self.text(CSS).filter(|css| !css.is_empty()),
        })
    }

    fn text(&self, name: &str) -> Option<String> {
        self.cleaned::<String>(name)
    }
}

impl RuniqueForm for FormContent {
    fn customize(form: &mut Forms) {
        for name in [NAME_OF_FORM, DESCRIPTION, CSS] {
            form.field(&TextField::plaintext(name));
            // Saved as it is written: its name may be empty for a while.
            form.field_required(name, false);
        }
        leave_labels_to_page(form);
    }
}
