//! The roles of the workflow and the automatic detection, in the row of the
//! module (`/notifications/features`). Its switch is the module's own, in the
//! menu: this row only takes its settings.
use runique::prelude::*;

use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_core::notifications::feature_settings;
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::{Choice, with_missing_choices},
    writing::translated_texts::{text, text_with},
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
    /// Asked before a scan draws the tab again, once it has edits.
    unsaved: String,
}

impl Settings {
    /// `None` when the bot doesn't answer, or has no row for the module.
    pub async fn ask(visit: &Visit) -> Option<Self> {
        let (answer, roles) = tokio::join!(
            read_answer::<Answer>(feature_settings::read(visit.engine(), visit.member.clone())),
            server_choices::roles(visit),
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
        Some(Self {
            roles: with_missing_choices(roles.unwrap_or_default(), &saved, "@"),
            validation_role: metadata.validation_role_id.clone().unwrap_or_default(),
            sanction_role: metadata.sanction_role_id.clone().unwrap_or_default(),
            ds_role: metadata.ds_role_id.clone().unwrap_or_default(),
            auto_detection: metadata.auto_detection_enabled.unwrap_or(true),
            unsaved: text_with("banner_unsaved_desc", &[("page", &text("da_page_title"))]),
        })
    }
}
