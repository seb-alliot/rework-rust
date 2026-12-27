//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstancesAnswer<'a> {
    pub instances: Vec<ShownInstance<'a>>,
    pub orphan_bans: Vec<ListedOrphan<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownInstance<'a> {
    #[serde(flatten)]
    pub instance: Value,
    pub status: &'static str,
    pub banned: bool,
    pub ban: Option<ShownBan<'a>>,
    pub authorized: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownBan<'a> {
    pub reason: Option<&'a str>,
    pub mode: &'a str,
    pub banned_by: &'a str,
    pub created_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedOrphan<'a> {
    pub id: &'a str,
    pub bot_client_id: Option<&'a str>,
    pub machine_fingerprint: Option<&'a str>,
    pub reason: Option<&'a str>,
    pub mode: &'a str,
    pub banned_by: &'a str,
    pub created_at: String,
}
