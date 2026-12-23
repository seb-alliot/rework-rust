//! `/dashboard/{guild_id}/staff-server`: the server of the staff tied to this
//! one, the roles copied between both. `?new=1` ties another, `?link=` opens
//! one.
use runique::{axum::extract::rejection::QueryRejection, prelude::*};

use crate::common::response::Failure;
use crate::guild::staff_server;
use crate::guild::staff_server::linked_servers;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice, SelectOption, keeping},
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/integrations/staff_servers.html";
const PATH: &str = "/staff-server";
const MODULE: &str = "staff_server";

const TEXTS: &[&str] = &[
    "common_add",
    "common_cancel",
    "common_delete",
    "common_error_occurred",
    "common_none",
    "common_reason_no_permission",
    "common_save",
    "common_select",
    "mp_module_off_title",
    "nav_modules",
    "staff_server_add_mapping_submit",
    "staff_server_cross_notifs_desc",
    "staff_server_cross_notifs_heading",
    "staff_server_details_tooltip",
    "staff_server_empty_desc",
    "staff_server_empty_title",
    "staff_server_err_role_required",
    "staff_server_field_main_log",
    "staff_server_field_main_role",
    "staff_server_field_recruitment_category",
    "staff_server_field_simple_role",
    "staff_server_field_staff_guild_id",
    "staff_server_field_staff_role_id",
    "staff_server_field_sync_mode",
    "staff_server_hint_bot_present",
    "staff_server_hint_recruitment_category",
    "staff_server_link_btn",
    "staff_server_link_submit",
    "staff_server_mappings_heading",
    "staff_server_modal_create_title",
    "staff_server_modal_mapping_title",
    "staff_server_no_mappings_desc",
    "staff_server_page_desc",
    "staff_server_page_title",
    "staff_server_sync_finished_toast",
    "staff_server_sync_tooltip",
    "staff_server_toggle_onboarding_desc",
    "staff_server_toggle_onboarding_title",
    "staff_server_toggle_recruitment_desc",
    "staff_server_toggle_recruitment_title",
];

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

#[derive(Default, Deserialize)]
pub struct Asked {
    new: Option<String>,
    link: Option<String>,
}

/// A tie, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Link {
    id: String,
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

/// What `pages/dashboard/integrations/staff_servers.html` shows.
#[derive(Serialize)]
struct StaffServerPage {
    may_manage: bool,
    is_off: bool,
    modules: String,
    address: String,
    api: String,
    /// `None` when the bot doesn't answer.
    links: Option<Vec<Card>>,
    count: String,
    form: Option<Form>,
    text: Texts,
}

#[derive(Serialize)]
struct Card {
    id: String,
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
    /// The roles of this server, for the open one.
    roles: Vec<Choice>,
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
    /// Every field that may be left empty.
    names: String,
    channels: Vec<Choice>,
    categories: Vec<Choice>,
    category_id: Option<String>,
    invites: bool,
    interviews: bool,
}

#[derive(Serialize)]
struct Place {
    name: &'static str,
    label: String,
    hint: String,
    channel_id: Option<String>,
}

#[derive(Serialize)]
struct Form {
    modes: Vec<SelectOption>,
    mode_hints: Vec<String>,
    roles: Vec<Choice>,
    channels: Vec<Choice>,
}

pub async fn staff_server(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let (shell, links) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_answer::<Vec<Link>>(linked_servers::read(visit.engine(), visit.member.clone())),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let mut page = StaffServerPage {
        may_manage: state.may_configure(MODULE),
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        address: link_to(id, PATH),
        api: format!("/api/dashboard/guilds/{id}{PATH}"),
        count: text_with(
            "staff_server_linked_count",
            &[("count", &links.as_ref().map_or(0, Vec::len).to_string())],
        ),
        links: None,
        form: None,
        text: texts(TEXTS),
    };
    if let Some(links) = links {
        if asked.new.is_some() && page.may_manage {
            let (roles, channels) = tokio::join!(
                form_choices::roles(&visit),
                form_choices::writable_channels(&visit)
            );
            page.form = Some(Form {
                modes: MODES
                    .iter()
                    .map(|(mode, name, _)| SelectOption::of(mode, name, *mode == MODES[0].0))
                    .collect(),
                mode_hints: MODES
                    .iter()
                    .map(|(_, name, hint)| format!("{} : {}", text(name), text(hint)))
                    .collect(),
                roles: roles.unwrap_or_default(),
                channels: channels.unwrap_or_default(),
            });
        }
        let mut cards = Vec::with_capacity(links.len());
        for link in links {
            let is_open = asked.link.as_ref() == Some(&link.id);
            cards.push(link.shown(&visit, is_open).await);
        }
        page.links = Some(cards);
    }
    Ok(visit.show(TEMPLATE, &shell, "staff_server", &page).await)
}

impl Link {
    async fn shown(self, visit: &Visit, is_open: bool) -> Card {
        let mode = MODES.iter().find(|(mode, ..)| *mode == self.sync_mode);
        let (roles, notifications) = if is_open {
            let (roles, notifications) = tokio::join!(form_choices::roles(visit), async {
                if self.is_main {
                    let places = read_answer::<StaffPlaces>(staff_server::channels::read(
                        visit.engine(),
                        visit.member.clone(),
                    ))
                    .await
                    .unwrap_or_default();
                    Some(self.notifications(places))
                } else {
                    None
                }
            });
            (roles.unwrap_or_default(), notifications)
        } else {
            (Vec::new(), None)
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
            roles,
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
            names: shown
                .iter()
                .map(|place| place.name)
                .chain(["staffRecruitmentCategoryId"])
                .collect::<Vec<_>>()
                .join(" "),
            channels: keeping(named("#", places.channels), &saved, "#"),
            categories: keeping(
                named("📁 ", places.categories),
                &[&self.staff_recruitment_category_id],
                "",
            ),
            category_id: self.staff_recruitment_category_id.clone(),
            invites: self.onboarding_invite_enabled,
            interviews: self.recruitment_on_staff_server,
            places: shown,
        }
    }
}

impl Role {
    fn of(name: Option<String>, color: Option<String>) -> Option<Self> {
        Some(Self { name: name?, color })
    }
}
