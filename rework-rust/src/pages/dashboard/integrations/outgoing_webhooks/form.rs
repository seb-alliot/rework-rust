//! The form of a webhook.
use runique::prelude::*;

use super::bot_answers::{Event, Webhook};
use guild_outgoing_webhooks::LONGEST_NAME;
use pages_core::dashboard::shared::writing::translated_texts::text;

/// The groups of the catalog.
const CATEGORIES: [(&str, &str); 5] = [
    ("members", "owh_cat_members"),
    ("moderation", "owh_cat_moderation"),
    ("tickets", "owh_cat_tickets"),
    ("community", "owh_cat_community"),
    ("server", "owh_cat_server"),
];

#[derive(Serialize)]
pub(super) struct Form {
    /// Where it is sent, the log staying filtered as it is.
    pub(super) address: String,
    is_new: bool,
    title: String,
    save: String,
    pub(super) name: String,
    pub(super) url: String,
    hears_all: bool,
    longest_name: usize,
    groups: Vec<Group>,
}

#[derive(Serialize)]
struct Group {
    label: String,
    is_picked: bool,
    events: Vec<Choice>,
}

#[derive(Serialize)]
struct Choice {
    name: String,
    description: String,
    is_picked: bool,
}

impl Form {
    pub(super) fn of(saved: Option<&Webhook>, catalog: &[Event], address: String) -> Self {
        let (title, save) = match saved {
            Some(_) => ("owh_form_edit_title", "common_save"),
            None => ("owh_form_create_title", "owh_form_create"),
        };
        Self {
            address,
            is_new: saved.is_none(),
            title: text(title),
            save: text(save),
            name: saved.map(|hook| hook.name.clone()).unwrap_or_default(),
            url: saved.map(|hook| hook.url.clone()).unwrap_or_default(),
            hears_all: saved.is_some_and(Webhook::hears_all),
            longest_name: LONGEST_NAME,
            groups: CATEGORIES
                .iter()
                .map(|(category, label)| {
                    let events: Vec<Choice> = catalog
                        .iter()
                        .filter(|event| event.category == *category)
                        .map(|event| Choice {
                            name: event.kind.clone(),
                            description: event.description.clone(),
                            is_picked: saved.is_some_and(|hook| hook.events.contains(&event.kind)),
                        })
                        .collect();
                    Group {
                        label: text(label),
                        is_picked: events.iter().all(|event| event.is_picked),
                        events,
                    }
                })
                .filter(|group: &Group| !group.events.is_empty())
                .collect(),
        }
    }
}
