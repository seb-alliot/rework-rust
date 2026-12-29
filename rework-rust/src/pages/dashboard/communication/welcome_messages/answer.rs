//! What the bot answers about the welcome: its messages, the thread opened for
//! a newcomer, and the tests of several versions.
use std::collections::HashMap;

use runique::chrono::{DateTime, Utc};
use runique::prelude::{serde_json::Value, *};

/// `/announcement`.
#[derive(Deserialize)]
pub struct MessagesAnswer {
    pub config: Messages,
}

/// What is said to who arrives, leaves or boosts, and the roles given alone.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Messages {
    pub welcome_enabled: bool,
    pub welcome_channel_id: Option<String>,
    pub welcome_message: Option<String>,
    pub welcome_image_enabled: bool,
    pub welcome_image_url: Option<String>,
    pub leave_enabled: bool,
    pub leave_channel_id: Option<String>,
    pub leave_message: Option<String>,
    pub leave_image_enabled: bool,
    pub leave_image_url: Option<String>,
    /// What the card editor drew; none for the usual card.
    pub welcome_card_design: Option<Value>,
    pub leave_card_design: Option<Value>,
    pub boost_card_design: Option<Value>,
    pub boost_enabled: bool,
    pub boost_channel_id: Option<String>,
    pub boost_message: Option<String>,
    pub boost_image_enabled: bool,
    pub boost_image_url: Option<String>,
    pub join_role_id: Option<String>,
    pub tag_auto_role_enabled: bool,
    pub tag_auto_role_id: Option<String>,
    pub status_scan_enabled: bool,
    pub status_scan_keyword: Option<String>,
    pub status_scan_role_id: Option<String>,
    /// `STATUS`, `ACTIVITY` or `BOTH`.
    pub status_scan_scope: Option<String>,
}

/// `/raid-protection`: only the role of the server's tag is read, which used to
/// be set there.
#[derive(Deserialize)]
pub struct ShieldAnswer {
    pub config: Option<Shield>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Shield {
    pub tag_role_enabled: bool,
    pub tag_role_id: Option<String>,
}

/// `/welcome-thread`.
#[derive(Deserialize)]
pub struct ThreadAnswer {
    pub config: Thread,
}

/// A field the bot leaves out keeps the usual value of a server.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Thread {
    pub enabled: bool,
    pub channel_id: Option<String>,
    pub thread_name_template: Option<String>,
    /// `public` or `private`.
    pub thread_mode: String,
    pub auto_archive_minutes: i64,
    pub typing_enabled: bool,
    pub inactivity_delete_enabled: bool,
    pub inactivity_delete_hours: i64,
    pub webhook_name: String,
    pub webhook_avatar_url: Option<String>,
    pub menu_enabled: bool,
    /// `buttons` or `select`.
    pub menu_style: String,
    pub menu_placeholder: Option<String>,
    pub embed_title: Option<String>,
    pub embed_description: Option<String>,
    pub embed_color: String,
    pub embed_image_url: Option<String>,
    pub embed_thumbnail_url: Option<String>,
    pub steps: Vec<Step>,
    pub pages: Vec<MenuPage>,
}

pub const USUAL_COLOR: &str = "#5865F2";
pub const USUAL_DELAY: i64 = 3000;

impl Default for Thread {
    fn default() -> Self {
        Self {
            enabled: false,
            channel_id: None,
            thread_name_template: None,
            thread_mode: "public".into(),
            auto_archive_minutes: 1440,
            typing_enabled: true,
            inactivity_delete_enabled: true,
            inactivity_delete_hours: 48,
            webhook_name: "Kotbo".into(),
            webhook_avatar_url: None,
            menu_enabled: true,
            menu_style: "buttons".into(),
            menu_placeholder: None,
            embed_title: None,
            embed_description: None,
            embed_color: USUAL_COLOR.into(),
            embed_image_url: None,
            embed_thumbnail_url: None,
            steps: Vec::new(),
            pages: Vec::new(),
        }
    }
}

/// A message of the sequence, sent before the menu.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Step {
    pub id: String,
    pub content: String,
    /// Who says it, when it isn't the usual sender.
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    pub delay_ms: Option<i64>,
}

/// A choice of the menu: it shows an embed, gives a role or opens a link.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MenuPage {
    pub id: String,
    pub label: String,
    pub emoji: Option<String>,
    pub summary: Option<String>,
    /// `EMBED`, `ROLE` or `LINK`.
    pub action_type: Option<String>,
    pub role_id: Option<String>,
    /// `ADD`, `REMOVE`, `TOGGLE` or `EXCLUSIVE`.
    pub role_action: Option<String>,
    /// The roles of a group replace one another.
    pub role_group: Option<String>,
    pub link_url: Option<String>,
    pub embed_title: Option<String>,
    pub embed_description: Option<String>,
    pub embed_color: Option<String>,
    pub embed_image_url: Option<String>,
    pub embed_thumbnail_url: Option<String>,
}

/// `/welcome-experiments`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Experiments {
    pub experiments: Vec<Experiment>,
    pub welcome: WelcomeNow,
    #[serde(default)]
    pub can_edit: bool,
}

/// What the versions are compared to.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WelcomeNow {
    pub welcome_enabled: bool,
    pub welcome_channel_id: Option<String>,
    pub welcome_message: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Experiment {
    pub id: String,
    pub name: String,
    pub hypothesis: Option<String>,
    /// `DRAFT`, `RUNNING` or `STOPPED`.
    pub status: String,
    pub primary_metric: String,
    pub variants: Vec<Variant>,
    /// The version applied to the server once the test stopped.
    pub winner_key: Option<String>,
    pub started_at: Option<DateTime<Utc>>,
    /// How many newcomers each version got, by its key.
    #[serde(default)]
    pub assigned: HashMap<String, i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Variant {
    pub key: String,
    pub name: String,
    pub weight: f64,
    /// None for the message of the server.
    pub message: Option<String>,
    /// None for what the server does.
    pub image_enabled: Option<bool>,
    pub thread_enabled: Option<bool>,
}

/// `/welcome-experiments/{id}/results`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Results {
    pub variants: Vec<VariantResult>,
    pub primary_metric: String,
    pub recommendation: Recommendation,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VariantResult {
    pub key: String,
    pub name: String,
    pub assigned: i64,
    pub metrics: HashMap<String, MetricResult>,
    pub messages_first_week: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricResult {
    /// The newcomers old enough to be measured.
    pub eligible: i64,
    pub rate: Option<f64>,
    /// None for the control itself.
    pub vs_control: Option<Comparison>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub uplift: Option<f64>,
    pub chance_to_beat: Option<f64>,
    pub p_value: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recommendation {
    /// `collecting`, `winner`, `control_wins` or `no_difference`.
    pub status: String,
    pub winner_key: Option<String>,
    pub needed_per_variant: Option<f64>,
}
