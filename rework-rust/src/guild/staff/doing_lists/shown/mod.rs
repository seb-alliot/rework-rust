//! The lists, their steps and their cards as the dashboard reads them.
mod cards;

use base_writing::format::iso_date;
use entities_team::{doing_list as list, doing_list_column as step, doing_list_event as event};
use runique::prelude::{serde_json::Value, *};

pub use cards::{ASSIGNEE, Around, Assignee, ShownCard};

/// What the thread of a card calls a comment.
pub const COMMENT: &str = "comment";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownList<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub name: &'a str,
    pub description: Option<&'a str>,
    pub modules: &'a [String],
    pub key: &'a str,
    pub next_number: i32,
    pub created_by_id: &'a str,
    pub created_at: String,
    pub updated_at: String,
}

pub fn list(list: &list::Model) -> ShownList<'_> {
    ShownList {
        id: &list.id,
        guild_id: &list.guild_id,
        name: &list.name,
        description: list.description.as_deref(),
        modules: list.modules.as_deref().unwrap_or_default(),
        key: &list.key,
        next_number: list.next_number,
        created_by_id: &list.created_by_id,
        created_at: iso_date(&list.created_at),
        updated_at: iso_date(&list.updated_at),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedStep<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub position: i32,
    pub wip_limit: Option<i32>,
    pub is_done: bool,
}

/// A step among those of its list.
pub fn step(step: &step::Model) -> ListedStep<'_> {
    ListedStep {
        id: &step.id,
        name: &step.name,
        position: step.position,
        wip_limit: step.wip_limit,
        is_done: step.is_done,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownStep<'a> {
    pub id: &'a str,
    pub list_id: &'a str,
    pub guild_id: &'a str,
    pub name: &'a str,
    pub position: i32,
    pub wip_limit: Option<i32>,
    pub is_done: bool,
    pub created_at: String,
    pub updated_at: String,
}

/// A step just written, with all it holds.
pub fn written_step(step: &step::Model) -> ShownStep<'_> {
    ShownStep {
        id: &step.id,
        list_id: &step.list_id,
        guild_id: &step.guild_id,
        name: &step.name,
        position: step.position,
        wip_limit: step.wip_limit,
        is_done: step.is_done,
        created_at: iso_date(&step.created_at),
        updated_at: iso_date(&step.updated_at),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownEvent<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub item_id: &'a str,
    pub actor_id: &'a str,
    pub actor_name: &'a str,
    pub kind: &'a str,
    pub body: Option<&'a str>,
    pub data: Option<&'a Value>,
    pub created_at: String,
    pub updated_at: String,
}

/// A line of a card's thread.
pub fn event(event: &event::Model) -> ShownEvent<'_> {
    ShownEvent {
        id: &event.id,
        guild_id: &event.guild_id,
        item_id: &event.item_id,
        actor_id: &event.actor_id,
        actor_name: &event.actor_name,
        kind: &event.kind,
        body: event.body.as_deref(),
        data: event.data.as_ref(),
        created_at: iso_date(&event.created_at),
        updated_at: iso_date(&event.updated_at),
    }
}
