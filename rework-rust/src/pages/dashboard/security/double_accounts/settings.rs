//! The roles of the workflow and the automatic detection, in the row of the
//! module (`/notifications/features`). Its switch is the module's own, in the
//! menu: this row only takes its settings.
use runique::prelude::serde_json::{self, json};
use runique::prelude::*;

use crate::guild::notifications::feature_settings;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::{
    form_choices::{self, Choice, keeping},
    member_visit::Visit,
};

/// `/notifications/features`.
#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    features: Vec<Feature>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Feature {
    feature_key: String,
    channel_id: Option<String>,
    secondary_channel_id: Option<String>,
    notification_role_id: Option<String>,
    #[serde(default)]
    notify_via_discord_channel: bool,
    #[serde(rename = "notifyViaDM", default)]
    notify_via_dm: bool,
    metadata: Option<Metadata>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Metadata {
    validation_role_id: Option<String>,
    sanction_role_id: Option<String>,
    ds_role_id: Option<String>,
    auto_detection_enabled: Option<bool>,
}

#[derive(Serialize)]
pub struct Settings {
    roles: Vec<Choice>,
    validation_role: String,
    sanction_role: String,
    ds_role: String,
    auto_detection: bool,
    /// The rest of the row, sent back as it is.
    kept: String,
}

impl Settings {
    /// `None` when the bot doesn't answer, or has no row for the module.
    pub async fn ask(visit: &Visit) -> Option<Self> {
        let (answer, roles) = tokio::join!(
            read_answer::<Answer>(feature_settings::read(visit.engine(), visit.member.clone())),
            form_choices::roles(visit),
        );
        let feature = answer?
            .features
            .into_iter()
            .find(|feature| feature.feature_key == "double_accounts")?;
        let metadata = feature.metadata.unwrap_or_default();
        let saved = [
            &metadata.validation_role_id,
            &metadata.sanction_role_id,
            &metadata.ds_role_id,
        ];
        let kept = json!({
            "channelId": feature.channel_id,
            "secondaryChannelId": feature.secondary_channel_id,
            "notificationRoleId": feature.notification_role_id,
            "notifyViaDiscordChannel": feature.notify_via_discord_channel,
            "notifyViaDM": feature.notify_via_dm,
        });
        Some(Self {
            roles: keeping(roles.unwrap_or_default(), &saved, "@"),
            validation_role: metadata.validation_role_id.clone().unwrap_or_default(),
            sanction_role: metadata.sanction_role_id.clone().unwrap_or_default(),
            ds_role: metadata.ds_role_id.clone().unwrap_or_default(),
            auto_detection: metadata.auto_detection_enabled.unwrap_or(true),
            kept: serde_json::to_string(&kept).unwrap_or_default(),
        })
    }
}
