//! Where the bot writes and the roles it knows: for the whole server, then for
//! each section.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{
    Asked, Section,
    answer::Feature,
    feature_groups::{self, Group},
    saved_settings::SavedSettings,
};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice, keeping},
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{text, text_with},
    },
};

/// The only section whose alerts the bot sends as these settings say.
const ALERTING: &str = "absences";

#[derive(Serialize)]
pub struct ChannelsAndRoles {
    settings: Vec<Setting>,
    roles: Vec<Setting>,
    switches: Vec<Switch>,
    channel_choices: Vec<Choice>,
    voice_choices: Vec<Choice>,
    role_choices: Vec<Choice>,
    /// Where to turn the activity measures back on.
    measures_off: Option<String>,
    groups: Vec<Group<Row>>,
    opened: Option<Opened>,
}

/// A channel or a role of the server.
#[derive(Serialize)]
struct Setting {
    name: &'static str,
    label: String,
    description: String,
    value: String,
    is_voice: bool,
}

#[derive(Serialize)]
struct Switch {
    name: &'static str,
    label: String,
    description: String,
    is_on: bool,
}

#[derive(Serialize)]
struct Row {
    name: String,
    summary: String,
    href: String,
    is_opened: bool,
}

/// The settings of the section `?feature=` names, shown under its row.
#[derive(Serialize)]
struct Opened {
    writes: String,
    /// What is saved besides the fields.
    body: Value,
    channel: String,
    role: String,
    alerts: Option<Alerts>,
}

#[derive(Serialize)]
struct Alerts {
    in_channel: bool,
    by_message: bool,
    webhook: String,
}

impl ChannelsAndRoles {
    pub async fn of(
        visit: &Visit,
        state: &page_frame::Overview,
        features: &[Feature],
        saved: SavedSettings,
        asked: &Asked,
    ) -> Self {
        let id = visit.guild_id();
        let opened = asked
            .feature
            .as_deref()
            .and_then(|key| features.iter().find(|feature| feature.feature_key == key));
        let (channels, voice, roles) = tokio::join!(
            form_choices::writable_channels(visit),
            form_choices::voice_channels(visit),
            form_choices::roles(visit),
        );
        let nothing = None;
        let own_channel = opened.map_or(&nothing, |feature| &feature.channel_id);
        let own_role = opened.map_or(&nothing, |feature| &feature.notification_role_id);
        Self {
            channel_choices: keeping(
                channels.unwrap_or_default(),
                &[
                    &saved.log_channel,
                    &saved.regulation_channel,
                    &saved.meeting_channel,
                    &saved.digest_channel,
                    &saved.public_channel,
                    &saved.config_channel,
                    &saved.news_channel,
                    own_channel,
                ],
                "#",
            ),
            voice_choices: keeping(
                voice.unwrap_or_default(),
                &[&saved.meeting_voice_channel],
                "#",
            ),
            role_choices: keeping(
                roles.unwrap_or_default(),
                &[
                    &saved.moderator_role,
                    &saved.staff_role,
                    &saved.trial_staff_role,
                    own_role,
                ],
                "@",
            ),
            measures_off: state.is_off("analytics").then(|| link_to(id, "/modules")),
            groups: feature_groups::grouped(features, &state.modules, &asked.q, |feature| {
                let is_opened = opened.is_some_and(|open| open.feature_key == feature.feature_key);
                let chosen = [&feature.channel_id, &feature.notification_role_id]
                    .into_iter()
                    .flatten()
                    .filter(|id| !id.is_empty())
                    .count();
                Row {
                    name: feature_groups::title_of(feature, &state.modules),
                    summary: match chosen {
                        0 => text("mcr_none_placeholder"),
                        _ => text_with("mcr_assigned_count", &[("count", &chosen.to_string())]),
                    },
                    href: Section::Salons.opening(
                        id,
                        &[
                            ("q", &asked.q),
                            ("feature", if is_opened { "" } else { &feature.feature_key }),
                        ],
                    ),
                    is_opened,
                }
            }),
            opened: opened.map(|feature| Opened::of(id, feature)),
            settings: settings(&saved),
            switches: vec![
                Switch {
                    name: "githubReleasesEnabled",
                    label: text("mcr_toggle_github_label"),
                    description: text("mcr_toggle_github_desc"),
                    is_on: saved.shows_github_releases,
                },
                Switch {
                    name: "crossServerSanctionsEnabled",
                    label: text("mcr_toggle_cross_server_label"),
                    description: text("mcr_toggle_cross_server_desc"),
                    is_on: saved.shares_sanctions,
                },
            ],
            roles: vec![
                Setting::new(
                    "moderatorRoleId",
                    "mcr_role_moderator_label",
                    "mcr_role_moderator_desc",
                    saved.moderator_role,
                ),
                Setting::new(
                    "baseStaffRoleId",
                    "mcr_role_base_staff_label",
                    "mcr_role_base_staff_desc",
                    saved.staff_role,
                ),
                Setting::new(
                    "testStaffRoleId",
                    "mcr_role_test_staff_label",
                    "mcr_role_test_staff_desc",
                    saved.trial_staff_role,
                ),
            ],
        }
    }
}

/// The channels, under the names `guild::settings` reads.
fn settings(saved: &SavedSettings) -> Vec<Setting> {
    let channel = |name, label, description, value: &Option<String>| {
        Setting::new(name, label, description, value.clone())
    };
    vec![
        channel(
            "logChannelId",
            "mcr_field_log_label",
            "mcr_field_log_desc",
            &saved.log_channel,
        ),
        channel(
            "regulationChannelId",
            "mcr_field_regulation_label",
            "mcr_field_regulation_desc",
            &saved.regulation_channel,
        ),
        channel(
            "meetingAnnouncementChannelId",
            "mcr_field_meeting_announce_label",
            "mcr_field_meeting_announce_desc",
            &saved.meeting_channel,
        ),
        Setting {
            is_voice: true,
            ..channel(
                "meetingVoiceChannelId",
                "mcr_field_meeting_voice_label",
                "mcr_field_meeting_voice_desc",
                &saved.meeting_voice_channel,
            )
        },
        channel(
            "digestChannelId",
            "mcr_field_digest_label",
            "mcr_field_digest_desc",
            &saved.digest_channel,
        ),
        channel(
            "publicChannelId",
            "mcr_field_public_label",
            "mcr_field_public_desc",
            &saved.public_channel,
        ),
        channel(
            "configChannelId",
            "mcr_field_config_label",
            "mcr_field_config_desc",
            &saved.config_channel,
        ),
        channel(
            "newsChannelId",
            "mcr_field_news_label",
            "mcr_field_news_desc",
            &saved.news_channel,
        ),
    ]
}

impl Setting {
    fn new(name: &'static str, label: &str, description: &str, value: Option<String>) -> Self {
        Self {
            name,
            label: text(label),
            description: text(description),
            value: value.unwrap_or_default(),
            is_voice: false,
        }
    }
}

impl Opened {
    fn of(guild_id: &str, feature: &Feature) -> Self {
        let alerts = (feature.feature_key == ALERTING).then(|| Alerts {
            in_channel: feature.notify_via_discord_channel,
            by_message: feature.notify_via_dm,
            webhook: feature
                .metadata
                .as_ref()
                .and_then(|metadata| metadata.get("webhookUrl")?.as_str())
                .unwrap_or_default()
                .to_owned(),
        });
        Self {
            writes: format!(
                "PATCH /api/dashboard/guilds/{guild_id}/notifications/features/{}",
                urlencoding::encode(&feature.feature_key)
            ),
            // The bot replaces the metadata: the webhook goes with the rest.
            body: match (&alerts, &feature.metadata) {
                (Some(_), Some(metadata)) if metadata.is_object() => json!({"metadata": metadata}),
                _ => json!({}),
            },
            channel: feature.channel_id.clone().unwrap_or_default(),
            role: feature.notification_role_id.clone().unwrap_or_default(),
            alerts,
        }
    }
}
