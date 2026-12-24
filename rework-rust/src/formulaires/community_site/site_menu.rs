//! The menu of the site. The bot replaces it as a whole, so its entries are sent
//! together: `entries` holds the key of each, in order, and `under-{key}` those of the
//! entries under it. The fields of an entry are named after its key.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::formulaires::shared::settings_parts::{ids_sent, several_ids};

const ENTRIES: &str = "entries";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SiteMenu {
    pub form: Forms,
}

impl SiteMenu {
    pub const NAME: &'static str = "site_menu";

    /// `sent`: the fields as they came, those of the entries having names of their own.
    pub fn body(&self, sent: &StrMap) -> Value {
        let entries: Vec<Value> = ids_sent(&self.form, ENTRIES)
            .iter()
            .filter_map(|key| {
                let under = sent.get(&format!("under-{key}"));
                let under = under.map(String::as_str).unwrap_or_default().split(',');
                let under = under.filter_map(|key| entry(sent, key.trim(), Vec::new()));
                entry(sent, key, under.collect())
            })
            .collect();
        json!({ "navigation": entries })
    }
}

/// The entry `key`; none without a label.
fn entry(sent: &StrMap, key: &str, children: Vec<Value>) -> Option<Value> {
    let value = |name: &str| {
        let value = sent.get(&format!("{name}-{key}"));
        value.map(|value| value.trim()).unwrap_or_default()
    };
    let label = value("label");
    if label.is_empty() {
        return None;
    }
    let target = match value("kind") {
        "page" => json!({ "type": "page", "pageId": value("pageId") }),
        "section" => json!({ "type": "section", "section": value("section") }),
        "url" => json!({ "type": "url", "href": value("href") }),
        _ => Value::Null,
    };
    Some(json!({ "id": value("id"), "label": label, "target": target, "children": children }))
}

impl FormAccess for SiteMenu {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        several_ids(form, ENTRIES);
    }
}

impl RuniqueForm for SiteMenu {}
