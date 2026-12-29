//! The thread of a card: its comments, and what happened to it, the latest
//! first.
use std::borrow::Cow;

use runique::chrono_tz::Tz;
use runique::prelude::serde_json::Value as Json;
use runique::prelude::*;

use super::{Rights, kinds::link_label, saved::Event};
use tools::writing::translated_texts::{day_and_time, text, text_with};

const COMMENT: &str = "comment";

#[derive(Serialize)]
pub struct Line<'a> {
    is_comment: bool,
    who: &'a str,
    when: String,
    /// A comment changed since it was written.
    is_edited: bool,
    body: &'a str,
    /// What happened, for the other lines: `Ana a créé la carte`.
    told: String,
    /// Its author may change it.
    may_change: bool,
    may_remove: bool,
    /// Where the comment is written; it is removed under it, at `/delete`.
    address: String,
}

/// The lines of `events`, for who reads the page. `comments`: where the
/// comments of the card are written.
pub fn lines<'a>(
    events: &'a [Event],
    comments: &str,
    member_id: &str,
    rights: Rights,
    zone: &Tz,
) -> Vec<Line<'a>> {
    let line = |event: &'a Event| {
        let is_comment = event.kind == COMMENT;
        let is_own = event.actor_id == member_id;
        Line {
            is_comment,
            who: &event.actor_name,
            when: day_and_time(&event.created_at, zone),
            is_edited: event.updated_at != event.created_at,
            body: event.body.as_deref().unwrap_or_default(),
            told: if is_comment {
                String::new()
            } else {
                told(event)
            },
            may_change: rights.may_edit && is_own,
            may_remove: rights.may_edit && (is_own || rights.is_admin),
            address: format!("{comments}/{}", event.id),
        }
    };
    events.iter().rev().map(line).collect()
}

/// What an event says, with the names it was written with.
fn told(event: &Event) -> String {
    let name = event.actor_name.as_str();
    let held = |field: &str| {
        let value = event.data.as_ref().and_then(|data| data.get(field));
        match value {
            Some(Json::String(text)) => Cow::Borrowed(text.as_str()),
            Some(Json::Null) | None => Cow::Borrowed(""),
            Some(other) => Cow::Owned(other.to_string()),
        }
    };
    let link = |key: &str| {
        text_with(
            key,
            &[
                ("name", name),
                ("from", &held("from")),
                ("link", &link_label(&held("type"), false)),
                ("to", &held("to")),
            ],
        )
    };
    match event.kind.as_str() {
        "created" => text_with("dl_ev_created", &[("name", name)]),
        "moved" => text_with(
            "dl_ev_moved",
            &[("name", name), ("from", &held("from")), ("to", &held("to"))],
        ),
        "assigned" => text_with(
            "dl_ev_assigned",
            &[("name", name), ("assignee", &held("name"))],
        ),
        "unassigned" => text_with("dl_ev_unassigned", &[("name", name)]),
        "updated" => {
            let fields = event
                .data
                .as_ref()
                .and_then(|data| data.get("fields"))
                .and_then(Json::as_array)
                .map(|fields| fields.iter().map(field_name).collect::<Vec<_>>())
                .unwrap_or_default();
            let fields = fields.join(", ").to_lowercase();
            text_with("dl_ev_updated", &[("name", name), ("fields", &fields)])
        }
        "linked" => link("dl_ev_linked"),
        "unlinked" => link("dl_ev_unlinked"),
        _ => name.to_string(),
    }
}

/// The name of a field of a card; the bot's own for one the page doesn't know.
fn field_name(field: &Json) -> String {
    let Some(name) = field.as_str() else {
        return field.to_string();
    };
    text(match name {
        "title" => "dl_card_field_title",
        "description" => "dl_card_field_description",
        "priority" => "dl_card_field_priority",
        "dueDate" => "dl_card_field_due",
        "labels" => "dl_card_field_labels",
        "checklist" => "dl_card_field_checklist",
        "type" => "dl_card_field_type",
        "estimate" => "dl_card_field_estimate",
        "parentId" => "dl_card_field_parent",
        _ => return name.to_string(),
    })
}
