//! What this page answers, as sent in JSON.
use runique::prelude::Serialize;

use base_writing::format::iso_date;
use entities_protection::spam_detection_config as settings;

#[derive(Serialize)]
pub struct ShownSpamPage<'a> {
    pub config: Option<ShownSpamSettings<'a>>,
    /// `null` when they can't be read.
    pub stats: Option<Calibration>,
}

/// What the scores of the last days say.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Calibration {
    pub total: usize,
    pub shadow: u32,
    pub pending_decision: u32,
    pub labeled_true: usize,
    pub labeled_false: usize,
    pub histogram: Vec<ListedHistogram>,
    pub signals: Vec<FiredSignal>,
    /// How many more the staff has to judge.
    pub labels_needed: usize,
}

#[derive(Serialize)]
pub struct FiredSignal {
    #[serde(rename = "type")]
    pub kind: String,
    pub count: u32,
    pub weight: f64,
}

#[derive(Serialize)]
pub struct ListedHistogram {
    pub from: usize,
    pub to: usize,
    pub count: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSpamSettings<'a> {
    pub guild_id: &'a str,
    pub enabled: bool,
    pub shadow_mode: bool,
    pub log_threshold: i32,
    pub delete_threshold: i32,
    pub timeout_threshold: i32,
    pub ban_threshold: i32,
    pub timeout_minutes: i32,
    pub alert_channel_id: Option<&'a str>,
    pub public_message_enabled: bool,
    pub public_message: Option<&'a str>,
    pub bypass_role_ids: &'a [String],
    pub bypass_channel_ids: &'a [String],
    pub typing_signal_enabled: bool,
    pub paste_signal_enabled: bool,
    pub cross_channel_enabled: bool,
    pub duplicate_enabled: bool,
    pub cadence_enabled: bool,
    pub content_enabled: bool,
    pub trust_enabled: bool,
    pub window_seconds: i32,
    pub cross_channel_threshold: i32,
    pub duplicate_similarity: f64,
    pub created_at: String,
    pub updated_at: String,
}

pub(super) fn settings_as_json(settings: &settings::Model) -> ShownSpamSettings<'_> {
    ShownSpamSettings {
        guild_id: &settings.guild_id,
        enabled: settings.enabled,
        shadow_mode: settings.shadow_mode,
        log_threshold: settings.log_threshold,
        delete_threshold: settings.delete_threshold,
        timeout_threshold: settings.timeout_threshold,
        ban_threshold: settings.ban_threshold,
        timeout_minutes: settings.timeout_minutes,
        alert_channel_id: settings.alert_channel_id.as_deref(),
        public_message_enabled: settings.public_message_enabled,
        public_message: settings.public_message.as_deref(),
        bypass_role_ids: settings.bypass_role_ids.as_deref().unwrap_or_default(),
        bypass_channel_ids: settings.bypass_channel_ids.as_deref().unwrap_or_default(),
        typing_signal_enabled: settings.typing_signal_enabled,
        paste_signal_enabled: settings.paste_signal_enabled,
        cross_channel_enabled: settings.cross_channel_enabled,
        duplicate_enabled: settings.duplicate_enabled,
        cadence_enabled: settings.cadence_enabled,
        content_enabled: settings.content_enabled,
        trust_enabled: settings.trust_enabled,
        window_seconds: settings.window_seconds,
        cross_channel_threshold: settings.cross_channel_threshold,
        duplicate_similarity: settings.duplicate_similarity,
        created_at: iso_date(&settings.created_at),
        updated_at: iso_date(&settings.updated_at),
    }
}
