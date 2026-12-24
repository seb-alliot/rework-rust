//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use std::collections::HashMap;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationsAnswer<'a> {
    pub notifications: Vec<ShownNotification<'a>>,
    pub next_cursor: Option<&'a str>,
    pub unread: i64,
    pub unread_by_guild: HashMap<String, i64>,
}

#[derive(Serialize)]
pub struct UpdatedAnswer {
    pub updated: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownNotification<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub guild_name: Option<&'a String>,
    pub user_id: &'a str,
    pub kind: &'a str,
    pub category: &'a str,
    pub title: &'a str,
    pub message: &'a str,
    #[serde(rename = "type")]
    pub kind_field: &'a str,
    pub link: Option<&'a str>,
    pub actor_id: Option<&'a str>,
    pub group_key: Option<&'a str>,
    pub count: i32,
    pub data: Option<&'a Value>,
    pub is_read: bool,
    pub archived_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}
