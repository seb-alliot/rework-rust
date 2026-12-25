//! `POST /dashboard/{guild_id}/tickets/macros/{macro_id}`: an answer the staff sends in
//! one click, `new` for one more. `guild::tickets::macros` saves it, and holds its own
//! route to the same rules.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use base::common::web::sent_values::cut_text;
use entities_support::ticket_macro;
use form_shared::{
    leave_labels_to_page,
    sent_columns::as_typed,
    sent_in_camel_case,
    settings_parts::{field_text, ids_sent, several_ids, toggle},
};

const LONGEST_KEYWORD: usize = 60;
const MOST_IN_A_LIST: usize = 50;

const NAMED: &str = "name";
const CONTENT: &str = "content";
const POSITION: &str = "position";
/// Separated by commas in the page, a list in the database.
const KEYWORDS: &str = "keywords";
const LISTS_OF_IDS: [&str; 2] = ["ticket_type_ids", "allowed_role_ids"];
const BOXES: [&str; 4] = [
    "enabled",
    "auto_send_on_open",
    "request_satisfaction",
    "close_ticket",
];

/// What is longer is cut.
static LONGEST: [(&str, usize); 7] = [
    (NAMED, 100),
    // What a Discord message holds: longer, sending would fail when the staff
    // clicks, not when the macro is saved.
    (CONTENT, 2000),
    ("category", 60),
    // A custom emoji, `<a:name:id>`, is longer than it looks.
    ("emoji", 64),
    ("set_ticket_type_id", 100),
    ("add_role_id", 40),
    ("remove_role_id", 40),
];

#[form(
    schema = ticket_macro,
    fields = [
        name, category, emoji, content, enabled, position, ticket_type_ids, allowed_role_ids,
        keywords, auto_send_on_open, set_ticket_type_id, add_role_id, remove_role_id,
        request_satisfaction, close_ticket
    ]
)]
pub struct MacroDetails;

impl MacroDetails {
    pub const NAME: &'static str = "macro";
    pub const NEEDS_NAME: &'static str = "api.ticket_macro_needs_name";
    pub const NEEDS_CONTENT: &'static str = "api.ticket_macro_needs_content";

    /// The text `sent` for `column`, within its length; `None` when it is empty.
    pub fn kept(column: &str, sent: &str) -> Option<String> {
        let longest = LONGEST.iter().find(|(name, _)| *name == column);
        let sent = sent.trim();
        let text = longest.map_or(sent, |(_, longest)| cut_text(sent, *longest));
        (!text.is_empty()).then(|| text.to_string())
    }

    /// The ids kept among those `sent`.
    pub fn ids_among<'a>(sent: impl Iterator<Item = &'a str>) -> Vec<String> {
        sent.filter(|id| !id.trim().is_empty())
            .take(MOST_IN_A_LIST)
            .map(str::to_string)
            .collect()
    }

    /// The keywords kept among those `sent`.
    pub fn keywords_among<'a>(sent: impl Iterator<Item = &'a str>) -> Vec<String> {
        sent.map(|keyword| cut_text(keyword.trim(), LONGEST_KEYWORD))
            .filter(|keyword| !keyword.is_empty())
            .take(MOST_IN_A_LIST)
            .map(str::to_string)
            .collect()
    }
}

#[async_trait]
impl RuniqueForm for MacroDetails {
    fn customize(form: &mut Forms) {
        as_typed(form, &LONGEST.map(|(name, _)| name));
        as_typed(form, &[KEYWORDS]);
        for name in LISTS_OF_IDS {
            several_ids(form, name);
        }
        for name in BOXES {
            toggle(form, name);
        }
        for (name, why) in [(NAMED, Self::NEEDS_NAME), (CONTENT, Self::NEEDS_CONTENT)] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(t(why).as_ref()));
            }
        }
        form.field_required(POSITION, false);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = field_text(self.forms(), name);
        let kept = if name == POSITION {
            let place = self.cleaned::<i32>(name).unwrap_or_default();
            Ord::max(place, 0).to_string()
        } else if name == KEYWORDS {
            json!(Self::keywords_among(sent.split(','))).to_string()
        } else if LISTS_OF_IDS.contains(&name) {
            let ids = ids_sent(self.forms(), name);
            json!(Self::ids_among(ids.iter().map(String::as_str))).to_string()
        } else if LONGEST.iter().any(|(text, _)| *text == name) {
            Self::kept(name, sent).unwrap_or_default()
        } else {
            return true;
        };
        self.add_value(name, &kept);
        true
    }
}
