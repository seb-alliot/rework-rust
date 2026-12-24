//! `/dashboard/{guild_id}/staff-server`: the server of the staff tied to this
//! one, the roles copied between both. `?link=` opens one. Htmx asks the same address
//! for a window: `?new=1` ties another, `?mapping=` pairs two roles of a tie.
mod writes;

use runique::{http::request::Request as Page, prelude::*};

use crate::common::response::Failure;
use crate::guild::staff_server;
use crate::guild::staff_server::linked_servers;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame::{self, Shell},
    shared::{
        form_choices::{self, Choice, SelectOption, keeping},
        htmx_forms::is_from_htmx,
        member_visit::{Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
};
pub use writes::{add_mapping, change_setting, remove_link, remove_mapping, sync_roles, tie};

const TEMPLATE: &str = "pages/dashboard/integrations/staff_servers.html";
/// What the forms change, for htmx.
const PART: &str = "pages/dashboard/integrations/_staff_servers_content.html";
/// What opens over the page, for htmx.
const WINDOW: &str = "pages/dashboard/integrations/_staff_server_window.html";
/// What they read the page under.
const NAME: &str = "staff_server";
/// What the windows read theirs under.
const WINDOW_NAME: &str = "window";
const PATH: &str = "/staff-server";
const MODULE: &str = "staff_server";

const TEXTS: &[&str] = &[
    "common_add",
    "common_delete",
    "common_error_occurred",
    "common_none",
    "common_reason_no_permission",
    "common_refresh",
    "mp_module_off_title",
    "nav_modules",
    "staff_server_cross_notifs_desc",
    "staff_server_cross_notifs_heading",
    "staff_server_details_tooltip",
    "staff_server_empty_desc",
    "staff_server_empty_title",
    "staff_server_field_recruitment_category",
    "staff_server_hint_recruitment_category",
    "staff_server_link_btn",
    "staff_server_mappings_heading",
    "staff_server_no_mappings_desc",
    "staff_server_page_desc",
    "staff_server_page_title",
    "staff_server_sync_tooltip",
    "staff_server_toggle_onboarding_desc",
    "staff_server_toggle_onboarding_title",
    "staff_server_toggle_recruitment_desc",
    "staff_server_toggle_recruitment_title",
    "staff_server_toggle_separate_pages_desc",
    "staff_server_toggle_separate_pages_title",
];

/// Those of the windows.
const WINDOW_TEXTS: &[&str] = &[
    "common_close",
    "common_none",
    "common_select",
    "staff_server_add_mapping_submit",
    "staff_server_field_main_log",
    "staff_server_field_main_role",
    "staff_server_field_simple_role",
    "staff_server_field_staff_guild_id",
    "staff_server_field_staff_role_id",
    "staff_server_field_sync_mode",
    "staff_server_hint_bot_present",
    "staff_server_link_submit",
    "staff_server_modal_create_title",
    "staff_server_modal_mapping_title",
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

/// What the address asks for.
#[derive(Default)]
struct Asked {
    link: Option<String>,
}

impl Asked {
    fn by(request: &Page) -> Self {
        Self {
            link: request.get_query("link").map(str::to_string),
        }
    }

    /// The open link, kept by what changes the page; empty for none.
    fn query(&self) -> String {
        let link = self.link.as_deref();
        link.map(|link| format!("?link={}", urlencoding::encode(link)))
            .unwrap_or_default()
    }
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

/// What `pages/dashboard/integrations/_staff_servers_content.html` shows.
#[derive(Serialize)]
struct StaffServerPage {
    may_manage: bool,
    is_off: bool,
    modules: String,
    address: String,
    /// What the address asks of the open link: `?link=…`, or nothing.
    open: String,
    /// `None` when the bot doesn't answer.
    links: Option<Vec<Card>>,
    count: String,
    /// Drawn beside what the form asked for, in place of the one of the page.
    is_beside: bool,
    text: Texts,
}

/// What `pages/dashboard/integrations/_staff_server_window.html` shows: one of both.
#[derive(Default, Serialize)]
struct Window {
    form: Option<Form>,
    mapping: Option<MappingForm>,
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
struct Form {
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
struct MappingForm {
    /// Where it is sent.
    address: String,
    roles: Vec<Choice>,
}

pub async fn staff_server(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let is_part = is_from_htmx(&request.headers);
    let mapped = request.get_query("mapping").map(str::to_string);
    if is_part && (mapped.is_some() || request.get_query("new").is_some()) {
        return asked_window(&engine, &visit, request, mapped.as_deref()).await;
    }
    let asked = Asked::by(&request);
    let Some((shell, page)) = load(&engine, &visit, &asked).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (template, shell) = if is_part {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, NAME, &page))
}

/// The window that ties a server, or the one that pairs two roles of the tie `mapped`.
async fn asked_window(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    mapped: Option<&str>,
) -> Result<Response, Failure> {
    let Some((_, state)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if !state.may_configure(MODULE) {
        let why = text("common_reason_no_permission");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    let mut window = Window {
        text: texts(WINDOW_TEXTS),
        ..Window::default()
    };
    let page = link_to(visit.guild_id(), PATH);
    if let Some(link) = mapped {
        let link = urlencoding::encode(link);
        window.mapping = Some(MappingForm {
            // The tie stays open behind it.
            address: format!("{page}/{link}/mappings?link={link}"),
            roles: form_choices::roles(visit).await.unwrap_or_default(),
        });
    } else {
        window.form = Some(Form::blank(visit, page).await);
    }
    Ok(render_page(request, WINDOW, None, WINDOW_NAME, &window))
}

/// `None` for a server the database doesn't know.
async fn load(
    engine: &AEngine,
    visit: &Visit,
    asked: &Asked,
) -> Result<Option<(Shell, StaffServerPage)>, Failure> {
    let (shell, links) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<Vec<Link>>(linked_servers::read(visit.engine(), visit.member.clone())),
    );
    let Some((shell, state)) = shell? else {
        return Ok(None);
    };
    let id = visit.guild_id();
    let mut page = StaffServerPage {
        may_manage: state.may_configure(MODULE),
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        address: link_to(id, PATH),
        open: asked.query(),
        count: text_with(
            "staff_server_linked_count",
            &[("count", &links.as_ref().map_or(0, Vec::len).to_string())],
        ),
        links: None,
        is_beside: false,
        text: texts(TEXTS),
    };
    if let Some(links) = links {
        let mut cards = Vec::with_capacity(links.len());
        for link in links {
            let is_open = asked.link.as_ref() == Some(&link.id);
            cards.push(link.shown(visit, is_open).await);
        }
        page.links = Some(cards);
    }
    Ok(Some((shell, page)))
}

impl Link {
    async fn shown(self, visit: &Visit, is_open: bool) -> Card {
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
            channels: keeping(named("#", places.channels), &saved, "#"),
            categories: keeping(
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
    async fn blank(visit: &Visit, address: String) -> Self {
        let (roles, channels) = tokio::join!(
            form_choices::roles(visit),
            form_choices::writable_channels(visit)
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
