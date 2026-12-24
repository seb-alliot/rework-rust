//! `POST /api/dashboard/guilds/{guild_id}/doing-lists` and
//! `PATCH /api/dashboard/guilds/{guild_id}/doing-lists/{list_id}`: a follow-up
//! list (`guild::doing_lists::create`, `guild::doing_lists::change`). The route
//! finds a free key, and writes the first steps (`columns`).
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use crate::{
    common::sent_values::cut,
    entities::doing_list,
    formulaires::shared::{leave_labels_to_page, refuse, texts_kept_in},
};

/// Each text, and how long it may be.
const TEXTS: [(&str, usize); 3] = [("name", 80), ("key", 10), ("description", 500)];
/// The modules whose elements a list may pin once it is linked to them.
const MODULES: [&str; 2] = ["suggestions", "tickets"];

#[form(schema = doing_list, fields = [name, key, description, modules])]
pub struct ListDetails;

impl ListDetails {
    /// `save` changes the list of the address, `{list_id}`, when there is one.
    pub const NAME: &'static str = "list";
}

#[async_trait]
impl RuniqueForm for ListDetails {
    fn customize(form: &mut Forms) {
        if let Some(name) = form.field_mut("name") {
            name.set_required(true, Some(&t("api.list_name_missing")));
        }
        for (name, longest) in TEXTS {
            form.field_attr(name, "maxlength", &longest.to_string());
        }
        form.field_required("key", false);
        leave_labels_to_page(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        let text = TEXTS.into_iter().find(|(text, _)| *text == name);
        let kept = match (name, text) {
            _ if sent.is_empty() => return true,
            ("key", Some((_, longest))) => {
                let key = cut(sent, longest).trim().to_uppercase();
                if !is_key(&key) {
                    return refuse(self.forms_mut(), name, "api.list_key_invalid");
                }
                key
            }
            (_, Some((_, longest))) => cut(sent, longest).to_string(),
            // A module unlinked keeps its elements already pinned: what is followed
            // isn't lost, no more is added.
            ("modules", _) => {
                let modules = texts_kept_in(sent, |module| MODULES.contains(&module));
                json!(modules.unwrap_or_default()).to_string()
            }
            _ => return true,
        };
        self.add_value(name, &kept);
        true
    }
}

/// A letter, then letters or digits, two in all at least (`BOUT`, `S3`).
fn is_key(key: &str) -> bool {
    key.len() >= 2
        && key.starts_with(|first: char| first.is_ascii_uppercase())
        && key
            .bytes()
            .all(|next| next.is_ascii_uppercase() || next.is_ascii_digit())
}
