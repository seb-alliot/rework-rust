//! The form that writes a prepared answer.
use runique::prelude::*;

use super::bot_answers::Macro;
use tools::{
    forms::form_choices::Choice,
    writing::translated_texts::{number, text, text_with},
};

/// A Discord message: longer, it wouldn't be sent.
const LONGEST: u32 = 2000;

pub(super) const LONGEST_NAME: usize = 100;

pub(super) const VARIABLES: [&str; 7] = [
    "user",
    "staff",
    "ticket_id",
    "ticket_channel",
    "ticket_link",
    "ticket_type",
    "server",
];

#[derive(Serialize)]
pub(super) struct Editor<'a> {
    title: String,
    /// Which one is changed, `new` for one more.
    pub(super) id: &'a str,
    closes_to: String,
    pub(super) name: &'a str,
    pub(super) category: &'a str,
    pub(super) emoji: &'a str,
    pub(super) content: &'a str,
    longest: u32,
    count: String,
    placeholder: String,
    marks: Vec<Mark>,
    types: &'a [Choice],
    picked_types: &'a [String],
    roles: &'a [Choice],
    picked_roles: &'a [String],
    pub(super) keywords: String,
    retype: &'a str,
    adds_role: &'a str,
    removes_role: &'a str,
    asks_rating: bool,
    closes: bool,
    sends_on_open: bool,
    pub(super) enabled: bool,
    position: i64,
}

#[derive(Serialize)]
struct Mark {
    token: String,
    label: String,
}

impl<'a> Editor<'a> {
    pub(super) fn of(
        opened: Option<&'a Macro>,
        tab: &str,
        types: &'a [Choice],
        roles: &'a [Choice],
    ) -> Self {
        let text_of =
            |field: fn(&Macro) -> Option<&str>| opened.and_then(field).unwrap_or_default();
        let content = text_of(|each| Some(&each.content));
        Self {
            title: text(if opened.is_some() {
                "tmac_edit_title"
            } else {
                "tmac_new"
            }),
            id: opened.map_or("new", |each| &each.id),
            closes_to: tab.to_string(),
            name: text_of(|each| Some(&each.name)),
            category: text_of(|each| each.category.as_deref()),
            emoji: text_of(|each| each.emoji.as_deref()),
            longest: LONGEST,
            count: text_with(
                "tkm2_count",
                &[
                    ("count", &number(content.encode_utf16().count() as i64)),
                    ("max", &number(i64::from(LONGEST))),
                ],
            ),
            content,
            placeholder: text_with("tmac_content_ph", &[("user", "{user}")]),
            marks: VARIABLES
                .iter()
                .map(|name| Mark {
                    token: format!("{{{name}}}"),
                    label: format!("{{{name}}}"),
                })
                .collect(),
            types,
            picked_types: opened.map_or(&[], |each| &each.ticket_type_ids),
            roles,
            picked_roles: opened.map_or(&[], |each| &each.allowed_role_ids),
            keywords: opened
                .map(|each| each.keywords.join(", "))
                .unwrap_or_default(),
            retype: text_of(|each| each.set_ticket_type_id.as_deref()),
            adds_role: text_of(|each| each.add_role_id.as_deref()),
            removes_role: text_of(|each| each.remove_role_id.as_deref()),
            asks_rating: opened.is_some_and(|each| each.request_satisfaction),
            closes: opened.is_some_and(|each| each.close_ticket),
            sends_on_open: opened.is_some_and(|each| each.auto_send_on_open),
            enabled: opened.is_none_or(|each| each.enabled),
            position: opened.map_or(0, |each| each.position),
        }
    }
}
