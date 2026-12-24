//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;

#[derive(Serialize)]
pub struct PresetsAnswer<'a> {
    pub presets: Vec<ShownPreset<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareTokenAnswer {
    pub share_token: String,
    pub share_url: String,
}

#[derive(Serialize)]
pub struct PresetAnswer<'a> {
    pub preset: ShownPreset<'a>,
}

#[derive(Serialize)]
pub struct CreatedPreset<'a> {
    pub preset: ShownPreset<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPreset<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub creator_id: &'a str,
    pub name: &'a str,
    pub description: Option<&'a str>,
    pub layout: &'a Value,
    pub is_public: bool,
    pub share_token: Option<&'a str>,
    pub created_at: String,
    pub updated_at: String,
}
