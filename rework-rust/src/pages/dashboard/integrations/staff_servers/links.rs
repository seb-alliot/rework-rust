//! The server tied to this one, and the roles copied.
use runique::prelude::*;

use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_staff_server as staff_server;
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::{Choice, SelectOption, with_missing_choices},
    writing::translated_texts::{text, text_with},
};

/// Which way the roles go: the bot's name, the text, what it means.
const MODES: [(&str, &str, &str); 3] = [
    (
        "MAIN_TO_STAFF",
        "staff_server_mode_main_to_staff",
        "staff_server_mode_main_to_staff_desc",
    ),
    (
        "STAFF_TO_MAIN",
        "staff_server_mode_staff_to_main",
        "staff_server_mode_staff_to_main_desc",
    ),
    (
        "BIDIRECTIONAL",
        "channel_links_direction_bidirectional",
        "staff_server_mode_bidirectional_desc",
    ),
];

/// A tie, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Link {
    pub(super) id: String,
    other_guild_name: String,
    other_guild_icon: Option<String>,
    is_main: bool,
    enabled: bool,
    sync_mode: String,
    hierarchy: Option<Hierarchy>,
    #[serde(default)]
    onboarding_invite_enabled: bool,
    #[serde(default)]
    recruitment_on_staff_server: bool,
    #[serde(default)]
    separate_staff_pages: bool,
    staff_recruitment_category_id: Option<String>,
    modlog_mirror_channel_id: Option<String>,
    sanction_report_channel_id: Option<String>,
    internal_report_channel_id: Option<String>,
    recruitment_alert_channel_id: Option<String>,
    offboarding_alert_channel_id: Option<String>,
    onboarding_invite_channel_id: Option<String>,
    role_mappings: Vec<Mapping>,
}

#[derive(Deserialize)]
struct Hierarchy {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mapping {
    id: String,
    main_role_name: Option<String>,
    main_role_color: Option<String>,
    staff_role_name: Option<String>,
    staff_role_color: Option<String>,
}

/// `/staff-server/channels`: those of the staff's server.
#[derive(Default, Deserialize)]
struct StaffPlaces {
    channels: Vec<Choice>,
    categories: Vec<Choice>,
}

#[derive(Serialize)]
pub(super) struct Card {
    pub(super) id: String,
    name: String,
    icon_url: Option<String>,
    kind: String,
    mode: String,
    mode_hint: String,
    hierarchy: Option<String>,
    is_on: bool,
    is_open: bool,
    delete_question: String,
    mappings: Vec<Pair>,
    notifications: Option<Notifications>,
}

#[derive(Serialize)]
struct Pair {
    id: String,
    main: Option<Role>,
    staff: Option<Role>,
}

#[derive(Serialize)]
struct Role {
    name: String,
    color: Option<String>,
}

/// What the staff's server is told, set from the main one.
#[derive(Serialize)]
struct Notifications {
    places: Vec<Place>,
    channels: Vec<Choice>,
    categories: Vec<Choice>,
    category_id: Option<String>,
    invites: bool,
    interviews: bool,
    separate_pages: bool,
}

#[derive(Serialize)]
struct Place {
    name: &'static str,
    label: String,
    hint: String,
    channel_id: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Form {
    /// Where it is sent.
    address: String,
    modes: Vec<SelectOption>,
    /// What each mode means.
    mode_hints: Vec<ModeHint>,
    roles: Vec<Choice>,
    channels: Vec<Choice>,
}

#[derive(Serialize)]
struct ModeHint {
    mode: &'static str,
    text: String,
}

/// Which role of the staff's server stands for which of this one.
#[derive(Serialize)]
pub(super) struct MappingForm {
    /// Where it is sent.
    pub(super) address: String,
    pub(super) roles: Vec<Choice>,
}

impl Link {
    pub(super) async fn shown(self, visit: &Visit, is_open: bool) -> Card {
        let mode = MODES.iter().find(|(mode, ..)| *mode == self.sync_mode);
        let notifications = if is_open && self.is_main {
            let places = staff_server::channels::read(visit.engine(), visit.member.clone());
            let places = read_answer::<StaffPlaces>(places).await;
            Some(self.notifications(places.unwrap_or_default()))
        } else {
            None
        };
        Card {
            kind: text(if self.is_main {
                "staff_server_badge_staff_server"
            } else {
                "staff_server_badge_main_server"
            }),
            mode: mode.map_or_else(|| self.sync_mode.clone(), |(_, name, _)| text(name)),
            mode_hint: mode.map_or_else(String::new, |(_, _, hint)| {
                text_with("ssl_mode_line", &[("mode", &text(hint))])
            }),
            delete_question: format!(
                "{}\n\n{}",
                text("staff_server_delete_modal_title"),
                text("staff_server_delete_modal_desc")
            ),
            mappings: self
                .role_mappings
                .into_iter()
                .map(|mapping| Pair {
                    id: mapping.id,
                    main: Role::of(mapping.main_role_name, mapping.main_role_color),
                    staff: Role::of(mapping.staff_role_name, mapping.staff_role_color),
                })
                .collect(),
            id: self.id,
            name: self.other_guild_name,
            icon_url: self.other_guild_icon,
            hierarchy: self.hierarchy.map(|hierarchy| hierarchy.name),
            is_on: self.enabled,
            is_open,
            notifications,
        }
    }

    fn notifications(&self, places: StaffPlaces) -> Notifications {
        let place = |name, field: &str, channel: &Option<String>| Place {
            name,
            label: text(&format!("staff_server_field_{field}")),
            hint: text(&format!("staff_server_hint_{field}")),
            channel_id: channel.clone(),
        };
        let shown = vec![
            place(
                "modlogMirrorChannelId",
                "modlog_mirror",
                &self.modlog_mirror_channel_id,
            ),
            place(
                "sanctionReportChannelId",
                "sanction_report",
                &self.sanction_report_channel_id,
            ),
            place(
                "internalReportChannelId",
                "internal_report",
                &self.internal_report_channel_id,
            ),
            place(
                "recruitmentAlertChannelId",
                "recruitment_alert",
                &self.recruitment_alert_channel_id,
            ),
            place(
                "offboardingAlertChannelId",
                "offboarding_alert",
                &self.offboarding_alert_channel_id,
            ),
            place(
                "onboardingInviteChannelId",
                "onboarding_invite",
                &self.onboarding_invite_channel_id,
            ),
        ];
        let named = |mark: &str, choices: Vec<Choice>| -> Vec<_> {
            choices
                .into_iter()
                .map(|choice| Choice {
                    name: format!("{mark}{}", choice.name),
                    ..choice
                })
                .collect()
        };
        let saved: Vec<_> = shown.iter().map(|place| &place.channel_id).collect();
        Notifications {
            channels: with_missing_choices(named("#", places.channels), &saved, "#"),
            categories: with_missing_choices(
                named("📁 ", places.categories),
                &[&self.staff_recruitment_category_id],
                "",
            ),
            category_id: self.staff_recruitment_category_id.clone(),
            invites: self.onboarding_invite_enabled,
            interviews: self.recruitment_on_staff_server,
            separate_pages: self.separate_staff_pages,
            places: shown,
        }
    }
}

impl Form {
    pub(super) async fn blank(visit: &Visit, address: String) -> Self {
        let (roles, channels) = tokio::join!(
            server_choices::roles(visit),
            server_choices::writable_channels(visit)
        );
        Self {
            address,
            modes: MODES
                .iter()
                .map(|(mode, name, _)| SelectOption::of(mode, name, *mode == MODES[0].0))
                .collect(),
            mode_hints: MODES
                .iter()
                .map(|(mode, _, hint)| ModeHint {
                    mode,
                    text: text(hint),
                })
                .collect(),
            roles: roles.unwrap_or_default(),
            channels: channels.unwrap_or_default(),
        }
    }
}

impl Role {
    fn of(name: Option<String>, color: Option<String>) -> Option<Self> {
        Some(Self { name: name?, color })
    }
}
