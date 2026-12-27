//! The settings of the channels, as the bot answers them. The templates take
//! them by their Rust names.
use runique::prelude::serde_json::{Map, Value};
use runique::prelude::*;

use dashboard_frame::visit::member_visit::Visit;
use guild_channels::management::management_settings;
use guild_core::access::Own;
use tools::answers::route_answers::read_answer;

pub async fn ask(visit: &Visit) -> Option<Answer> {
    read_answer(management_settings::read(
        visit.engine(),
        Own(visit.member.clone()),
    ))
    .await
}

/// `/channels-management`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub stats_enabled: bool,
    /// Kept whole: the bot replaces it with what the page sends, and has more in
    /// it than the page shows.
    pub stats_config: Option<Map<String, Value>>,
    pub temp_voice_enabled: bool,
    pub temp_voice_channel_id: Option<String>,
    pub temp_voice_category_id: Option<String>,
    pub temp_voice_name_template: Option<String>,
    pub temp_voice_required_role_id: Option<String>,
    pub temp_voice_defaults: Policy,
    /// Kept whole too: a row of the list is changed in it.
    pub temp_voice_generators: Vec<Value>,
    pub temp_voice_access_request: AccessRequest,
    pub temp_voice_mod_permissions: ModPermissions,
    pub honeypot_enabled: bool,
    pub honeypot_channel_id: Option<String>,
    pub honeypot_sanction: String,
    pub honeypot_reinvite: bool,
    pub honeypot_grace_seconds: i64,
    pub honeypot_duration_min: Option<i64>,
    pub honeypot_show_count: bool,
    pub honeypot_catch_count: i64,
    pub honeypot_notice_title: Option<String>,
    pub honeypot_notice_desc: Option<String>,
}

/// How a temporary channel is made. The bot always answers it whole.
#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all(deserialize = "camelCase"))]
pub struct Policy {
    pub user_limit: u32,
    pub lock_on_create: bool,
    pub auto_allow_role_ids: Vec<String>,
    pub text_chat: String,
    pub owner_powers: Vec<String>,
    /// The bot's own names. Only the server has them, not each generator.
    pub visibilite: String,
    pub reglages_perso: bool,
}

/// `defaultTempVoicePolicy`.
impl Default for Policy {
    fn default() -> Self {
        Self {
            user_limit: 0,
            lock_on_create: false,
            auto_allow_role_ids: Vec::new(),
            text_chat: "inherit".to_string(),
            owner_powers: ["mute", "deafen", "move"].map(str::to_string).to_vec(),
            visibilite: "tous".to_string(),
            reglages_perso: true,
        }
    }
}

/// A voice channel that makes temporary ones, besides the main one.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all(deserialize = "camelCase"))]
pub struct Generator {
    pub channel_id: Option<String>,
    pub category_id: Option<String>,
    pub name_template: String,
    pub required_role_id: Option<String>,
    #[serde(flatten)]
    pub policy: Policy,
    /// How its panel looks; `None` for what the server picked.
    pub panel_mode: Option<String>,
    pub panel_components: Option<String>,
    pub state_layout: Option<String>,
    pub state_colors: Option<String>,
    pub reservation_fallback_mode: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub struct AccessRequest {
    pub enabled: bool,
    pub responders: String,
    pub notify_via: String,
    pub notify_channel_id: Option<String>,
    pub request_expires_minutes: i64,
    pub deny_cooldown_minutes: i64,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub struct ModPermissions {
    pub can_rename: bool,
    pub can_change_limit: bool,
    pub can_lock: bool,
    pub can_change_write_mode: bool,
    pub can_kick_or_ban: bool,
    pub can_reserve: bool,
    pub can_transfer: bool,
    pub panel_compact_mode: bool,
    pub reservable_role_ids: Vec<String>,
    pub reservation_overflow: String,
    pub reservation_fallback_channel_id: Option<String>,
    pub reservation_fallback_mode: String,
    pub panel_mode: String,
    pub panel_components: String,
    pub state_layout: String,
    pub state_colors: String,
    pub per_generator_presentation: bool,
    pub owner_mention_placement: String,
    pub handover_dm_enabled: bool,
    pub handover_delay_seconds: i64,
    pub claim_embed_enabled: bool,
    pub claim_who: String,
    pub moderator_claim_override: bool,
    pub delete_when_empty: bool,
}
