//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;

use base_writing::format::IsoDate;
use entities_settings::dashboard_layout_preset::Model;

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

/// A layout kept under a name.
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
    pub created_at: IsoDate,
    pub updated_at: IsoDate,
}

impl<'a> From<&'a Model> for ShownPreset<'a> {
    fn from(preset: &'a Model) -> Self {
        Self {
            id: &preset.id,
            guild_id: &preset.guild_id,
            creator_id: &preset.creator_id,
            name: &preset.name,
            description: preset.description.as_deref(),
            layout: &preset.layout,
            is_public: preset.is_public,
            share_token: preset.share_token.as_deref(),
            created_at: IsoDate(preset.created_at),
            updated_at: IsoDate(preset.updated_at),
        }
    }
}
