//! The form that writes a prepared answer.
use runique::prelude::*;

use super::bot_answers::Macro;
use pages_core::dashboard::shared::{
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
pub(super) struct Editor {
    title: String,
    /// Which one is changed, `new` for one more.
    pub(super) id: String,
    closes_to: String,
    pub(super) name: String,
    pub(super) category: String,
    pub(super) emoji: String,
    pub(super) content: String,
    longest: u32,
    count: String,
    placeholder: String,
    marks: Vec<Mark>,
    types: Vec<Choice>,
    picked_types: Vec<String>,
    roles: Vec<Choice>,
    picked_roles: Vec<String>,
    pub(super) keywords: String,
    retype: String,
    adds_role: String,
    removes_role: String,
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

impl Editor {
    pub(super) fn of(
        opened: Option<&Macro>,
        tab: &str,
        types: Vec<Choice>,
        roles: Vec<Choice>,
    ) -> Self {
        let owned = |value: &Option<String>| value.clone().unwrap_or_default();
        let content = opened.map(|each| each.content.clone()).unwrap_or_default();
        Self {
            title: text(if opened.is_some() {
                "tmac_edit_title"
            } else {
                "tmac_new"
            }),
            id: opened.map_or_else(|| "new".to_string(), |each| each.id.clone()),
            closes_to: tab.to_string(),
            name: opened.map(|each| each.name.clone()).unwrap_or_default(),
            category: opened.map(|each| owned(&each.category)).unwrap_or_default(),
            emoji: opened.map(|each| owned(&each.emoji)).unwrap_or_default(),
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
            picked_types: opened
                .map(|each| each.ticket_type_ids.clone())
                .unwrap_or_default(),
            roles,
            picked_roles: opened
                .map(|each| each.allowed_role_ids.clone())
                .unwrap_or_default(),
            keywords: opened
                .map(|each| each.keywords.join(", "))
                .unwrap_or_default(),
            retype: opened
                .map(|each| owned(&each.set_ticket_type_id))
                .unwrap_or_default(),
            adds_role: opened
                .map(|each| owned(&each.add_role_id))
                .unwrap_or_default(),
            removes_role: opened
                .map(|each| owned(&each.remove_role_id))
                .unwrap_or_default(),
            asks_rating: opened.is_some_and(|each| each.request_satisfaction),
            closes: opened.is_some_and(|each| each.close_ticket),
            sends_on_open: opened.is_some_and(|each| each.auto_send_on_open),
            enabled: opened.is_none_or(|each| each.enabled),
            position: opened.map_or(0, |each| each.position),
        }
    }
}
