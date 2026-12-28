//! What the bot answers of the appeals of a server: its settings, its forms, and what the
//! member signed in may contest.
use std::collections::HashMap;

use runique::prelude::{serde_json::Value, *};

/// `GET /api/public/appeal/{guild_id}`
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Appeals {
    pub guild_name: Option<String>,
    pub guild_icon: Option<String>,
    pub welcome_text: Option<String>,
    pub form: Option<SavedForm>,
    /// A warning doesn't ask what a ban asks: the forms of some kinds of sanctions.
    #[serde(default)]
    pub forms_by_type: HashMap<String, Option<SavedForm>>,
    pub viewer: Option<Viewer>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedForm {
    #[serde(default)]
    pub structure: Value,
    #[serde(default)]
    pub theme: Value,
    pub custom_css: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Viewer {
    pub user_id: String,
    pub username: Option<String>,
    pub eligibility: Eligibility,
    pub latest_appeal: Option<LatestAppeal>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Eligibility {
    #[serde(default)]
    pub eligible: bool,
    pub blocked_by: Option<String>,
    pub cooldown_ends_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub banned: bool,
    pub ban_reason: Option<String>,
    #[serde(default)]
    pub sanctions: Vec<Sanction>,
    pub max_selectable: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sanction {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub type_label: String,
    pub reason: Option<String>,
    pub moderator_tag: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LatestAppeal {
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub decided_at: Option<DateTime<Utc>>,
    pub decision_reason: Option<String>,
    pub info_request: Option<String>,
    pub info_response: Option<String>,
    pub messages: Option<Vec<SavedMessage>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedMessage {
    pub author: Option<String>,
    pub content: String,
    pub created_at: Option<DateTime<Utc>>,
}
