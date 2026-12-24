//! What the bot answers about the prepared answers and the signature.
use runique::prelude::{serde_json, *};

/// `/tickets/macros`.
#[derive(Deserialize)]
pub(super) struct Answer {
    pub(super) macros: Vec<Macro>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Macro {
    #[serde(skip_serializing)]
    pub(super) id: String,
    pub(super) name: String,
    pub(super) category: Option<String>,
    pub(super) emoji: Option<String>,
    pub(super) content: String,
    pub(super) enabled: bool,
    pub(super) position: i64,
    #[serde(default)]
    pub(super) ticket_type_ids: Vec<String>,
    #[serde(default)]
    pub(super) allowed_role_ids: Vec<String>,
    #[serde(default)]
    pub(super) keywords: Vec<String>,
    pub(super) auto_send_on_open: bool,
    pub(super) set_ticket_type_id: Option<String>,
    pub(super) add_role_id: Option<String>,
    pub(super) remove_role_id: Option<String>,
    pub(super) request_satisfaction: bool,
    pub(super) close_ticket: bool,
    #[serde(skip_serializing)]
    pub(super) usage_count: i64,
}

/// `/tickets/signature`: that of who reads the page.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SignatureAnswer {
    pub(super) content: String,
    pub(super) send_as_me: bool,
}

/// `/tickets/config`, of which only the kinds of tickets.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Config {
    #[serde(default)]
    pub(super) ticket_types: serde_json::Value,
}
