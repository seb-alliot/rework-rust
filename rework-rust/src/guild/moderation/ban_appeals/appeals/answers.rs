//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;

#[derive(Serialize)]
pub struct AppealsAnswer {
    pub appeals: Vec<Value>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppealAnswer<'a> {
    pub appeal: Value,
    pub sanctions: Vec<ListedPastSanction<'a>>,
    pub previous_appeals: Vec<ListedEarlierAppeal<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedPastSanction<'a> {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: &'a str,
    pub status: &'a str,
    pub reason: String,
    pub created_at: String,
    pub moderator_tag: Option<String>,
    pub archived_at: Option<String>,
    pub appealable: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedEarlierAppeal<'a> {
    pub id: String,
    pub status: &'a str,
    pub created_at: String,
    pub decided_at: Option<String>,
    pub decision_reason: Option<String>,
}
