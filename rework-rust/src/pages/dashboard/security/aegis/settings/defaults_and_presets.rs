//! The settings a server starts from, and the presets.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_automod::formulaires::AegisSettings;
use page_settings_cards::{self as settings_cards, Config};
use tools::forms::form_choices::Choice;

/// What the bot takes when it has nothing saved.
pub fn defaults() -> Config {
    let Value::Object(defaults) = json!({
        "enabled": false,
        "trainingConsent": null,
        "reviewThreshold": 80,
        "autoThreshold": 95,
        "autoAction": "DELETE_AND_WARN",
        "warnWeight": 2,
        "timeoutMinutes": 10,
        "notifyMember": true,
        "reviewChannelId": null,
        "exemptChannelIds": [],
        "exemptRoleIds": [],
        "analyzeToxicity": true,
        "analyzeEmotions": true,
        "analyzeTopics": true,
        "analyzeMessages": true,
        "analyzeThreads": true,
        "analyzeVoiceChats": true,
        "analyzeExempt": true,
        "analyzeEdits": true,
        "analyzeNicknames": false,
        "analyzeTickets": true,
        "ticketPriorityBoost": false,
        "conflictEnabled": false,
        "conflictWindowSec": 120,
        "conflictMessageThreshold": 4,
        "conflictSlowmodeSec": 10,
        "conflictDurationMin": 10,
        "harassmentEnabled": false,
        "harassmentWindowMin": 30,
        "harassmentThreshold": 3,
        "harassmentAction": "ALERT",
        "harassmentLongDays": 30,
        "harassmentLongThreshold": 5,
        "distressEnabled": false,
        "distressThreshold": 95,
        "distressChannelId": null,
        "distressCooldownHours": 24,
    }) else {
        unreachable!()
    };
    defaults
}

/// The presets of sensitivity (`aegisFormat.ts`): review, then automatic.
pub(super) const PRESETS: [(&str, i64, i64); 3] = [
    ("tolerant", 88, 97),
    ("balanced", 80, 95),
    ("strict", 70, 90),
];

#[derive(Serialize)]
pub(super) struct Preset {
    pub(super) value: &'static str,
    pub(super) label: String,
    pub(super) icon: &'static str,
    pub(super) title: &'static str,
    /// The thresholds it sets, for the page's script.
    pub(super) review: i64,
    pub(super) auto: i64,
}

/// Gives `form` the places and the roles its lists offer: those of the server, and those
/// `config` holds, even gone from Discord.
pub async fn offer(visit: &Visit, config: &Config, form: &mut AegisSettings, is_in_modules: bool) {
    let mut give = |column: &str, name: &str, offered: Option<Vec<Choice>>| {
        let mut saved = settings_cards::listed(config, name);
        saved.push(settings_cards::setting_text(config, name));
        let saved = saved.into_iter().map(|id| (id.clone(), id));
        let offered = offered.unwrap_or_default().into_iter();
        let offered = offered.map(|choice| (choice.id, choice.name)).chain(saved);
        form.offer(column, offered.filter(|(id, _)| !id.is_empty()).collect());
    };
    if is_in_modules {
        let channels = server_choices::text_channels(visit).await;
        give("distress_channel_id", "distressChannelId", channels);
        return;
    }
    let (channels, places, roles) = tokio::join!(
        server_choices::text_channels(visit),
        server_choices::categories_and_channels(visit),
        server_choices::roles(visit),
    );
    give("review_channel_id", "reviewChannelId", channels);
    give("exempt_channel_ids", "exemptChannelIds", places);
    give("exempt_role_ids", "exemptRoleIds", roles);
}
