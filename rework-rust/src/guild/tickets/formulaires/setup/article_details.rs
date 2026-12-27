//! `POST /dashboard/{guild_id}/tickets/articles/{article_id}`: an article of the support,
//! `new` for one more. `guild::tickets::articles` saves it, and holds its own route to the
//! same rules.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use base_writing::sent_values::cut_text;
use entities_support::ticket_kb_article;
use form_shared::{
    leave_labels_to_page, once_each,
    sent_columns::as_typed,
    sent_in_camel_case,
    settings_parts::{field_text, ids_sent, several_ids, toggle},
};

const POSITION: &str = "position";
/// Separated by commas in the page, a list in the database.
const KEYWORDS: &str = "keywords";
const TYPES: &str = "ticket_type_ids";

/// What is longer is cut.
static LONGEST: [(&str, usize); 3] = [
    ("title", 100),
    ("category", 60),
    ("content", ArticleDetails::LONGEST_CONTENT),
];

#[form(
    schema = ticket_kb_article,
    fields = [title, category, content, keywords, ticket_type_ids, enabled, position]
)]
pub struct ArticleDetails;

impl ArticleDetails {
    pub const NAME: &'static str = "article";
    pub const NEEDS_TITLE: &'static str = "api.ticket_article_needs_title";
    pub const NEEDS_CONTENT: &'static str = "api.ticket_article_needs_content";
    /// Longer, it wouldn't fit in the embed Discord shows it in.
    pub const LONGEST_CONTENT: usize = 3500;

    /// The text `sent` for `column`, within its length; `None` when it is empty.
    pub fn kept(column: &str, sent: &str) -> Option<String> {
        let longest = LONGEST.iter().find(|(name, _)| *name == column);
        let sent = sent.trim();
        let text = longest.map_or(sent, |(_, longest)| cut_text(sent, *longest));
        (!text.is_empty()).then(|| text.to_string())
    }

    /// The words kept among those `sent`, once each.
    pub fn keywords_among<'a>(sent: impl Iterator<Item = &'a str>) -> Vec<String> {
        kept_among(sent, 30, 40)
    }

    /// The kinds of tickets kept among those `sent`, once each.
    pub fn types_among<'a>(sent: impl Iterator<Item = &'a str>) -> Vec<String> {
        kept_among(sent, 25, 100)
    }
}

fn kept_among<'a>(sent: impl Iterator<Item = &'a str>, most: usize, longest: usize) -> Vec<String> {
    let texts = sent.map(|text| cut_text(text.trim(), longest).to_string());
    let mut kept = once_each(texts.filter(|text| !text.is_empty()));
    kept.truncate(most);
    kept
}

#[async_trait]
impl RuniqueForm for ArticleDetails {
    fn customize(form: &mut Forms) {
        as_typed(form, &LONGEST.map(|(name, _)| name));
        as_typed(form, &[KEYWORDS]);
        several_ids(form, TYPES);
        toggle(form, "enabled");
        for (name, why) in [
            ("title", Self::NEEDS_TITLE),
            ("content", Self::NEEDS_CONTENT),
        ] {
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
        } else if name == TYPES {
            let ids = ids_sent(self.forms(), name);
            json!(Self::types_among(ids.iter().map(String::as_str))).to_string()
        } else if LONGEST.iter().any(|(text, _)| *text == name) {
            Self::kept(name, sent).unwrap_or_default()
        } else {
            return true;
        };
        self.add_value(name, &kept);
        true
    }
}
