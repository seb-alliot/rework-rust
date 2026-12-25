//! `POST /api/dashboard/guilds/{guild_id}/doing-lists` and
//! `PATCH /api/dashboard/guilds/{guild_id}/doing-lists/{list_id}`: a follow-up
//! list (`guild::doing_lists::create`, `guild::doing_lists::change`). The route
//! finds a free key, and writes the first steps (`columns`).
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use base::common::web::sent_values::cut_text;
use entities_team::doing_list;
use form_shared::{
    leave_labels_to_page, refuse,
    settings_parts::{field_text, id_sent, ids_sent, several_ids},
};

/// Each text, and how long it may be.
const TEXTS: [(&str, usize); 3] = [("name", 80), ("key", 10), ("description", 500)];
/// The modules whose elements a list may pin once it is linked to them. One unlinked
/// keeps its elements already pinned: what is followed isn't lost, no more is added.
const MODULES: &str = "modules";

#[form(schema = doing_list, fields = [name, key, description])]
pub struct ListDetails;

impl ListDetails {
    pub const NAME: &'static str = "list";

    /// What the route reads. Without a key, it draws one from the name of a new list,
    /// and leaves that of the others.
    pub fn body(&self) -> Value {
        let form = &self.form;
        let mut body = json!({
            "name": field_text(form, "name"),
            "description": id_sent(form, "description"),
            MODULES: ids_sent(form, MODULES),
        });
        let key = field_text(form, "key");
        if !key.is_empty() {
            body["key"] = json!(key);
        }
        body
    }
}

#[async_trait]
impl RuniqueForm for ListDetails {
    fn customize(form: &mut Forms) {
        for (name, _) in TEXTS {
            form.field(&TextField::plaintext(name));
        }
        several_ids(form, MODULES);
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
                let key = cut_text(sent, longest).trim().to_uppercase();
                if !is_key(&key) {
                    return refuse(self.forms_mut(), name, "api.list_key_invalid");
                }
                key
            }
            (_, Some((_, longest))) => cut_text(sent, longest).to_string(),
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
