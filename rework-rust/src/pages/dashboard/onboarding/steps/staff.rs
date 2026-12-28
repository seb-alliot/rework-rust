//! Who moderates, among the roles of the server or some the bot makes, and the channel
//! where it writes to them.
use runique::prelude::*;

use crate::{
    PATH,
    channel_picker::{AskedChannel, ChannelPicker},
    presets::staff_ladders::{POLES, Rung, STRUCTURES, Structure, USUAL_POLES, is_pole},
    screen_frame::Frame,
    server_content::{ServerContent, ServerRole, is_about},
    server_language::ServerLanguage,
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use forms_server_settings::{ServerStaff, StaffLadder};
use tools::{
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/dashboard/onboarding/steps/staff.html";

const ALERTS: AskedChannel = AskedChannel {
    id: "staff-alert",
    purpose: "staffAlerts",
    label: "onb_staff_alert_label",
    hint: "onb_staff_alert_hint",
    none: "onb_logs_channel_none",
    create: "onb_channel_create_alerts",
    words: &["alert", "staff", "mod", "log"],
};

/// What the name of a role of the staff holds.
const STAFF_WORDS: &[&str] = &["mod", "admin", "staff", "resp", "helper", "support"];
/// How many are ticked at first.
const MOST_SUGGESTED: usize = 4;

const TEXTS: &[&str] = &[
    "obx_continue",
    "obx_creating",
    "obx_saving",
    "obx_sf_none",
    "obx_skip",
    "onb_staff_ladder_hint",
    "onb_staff_ladder_title",
    "onb_staff_lead",
    "onb_staff_mode_create",
    "onb_staff_mode_create_hint",
    "onb_staff_mode_existing",
    "onb_staff_mode_existing_hint",
    "onb_staff_mode_label",
    "onb_staff_pick",
    "onb_staff_poles_hint",
    "onb_staff_poles_label",
    "onb_staff_preview_hint",
    "onb_staff_preview_title",
    "onb_staff_structure_label",
    "onb_staff_title",
];

/// What `steps/staff.js` says.
const SAID: &[&str] = &[
    "onb_staff_create_action",
    "onb_staff_created",
    "onb_staff_roles_create_failed",
    "onb_staff_save_failed",
    "onb_staff_selected",
];

#[derive(Serialize)]
struct StaffScreen {
    address: String,
    staff_form: &'static str,
    ladder_form: &'static str,
    frame: Frame,
    /// Of `_staff_roles.html`.
    listed: StaffRoles,
    /// The roles ticked at first.
    suggested: Vec<String>,
    structures: Vec<StructureCard>,
    poles: Vec<ShownRung>,
    usual_poles: [&'static str; 2],
    alerts: ChannelPicker,
    said: &'static Texts,
    text: &'static Texts,
}

/// The roles to tick, which `writes/new_roles_and_channels.rs` draws again.
#[derive(Serialize)]
pub struct StaffRoles {
    pub roles: Vec<ServerRole>,
    pub none: String,
    /// What the bot has just made.
    pub made: Option<MadeRoles>,
}

#[derive(Serialize)]
pub struct MadeRoles {
    /// Found there already or not.
    pub ids: Vec<String>,
    pub count_created: usize,
    pub warnings: Vec<String>,
}

#[derive(Serialize)]
struct StructureCard {
    key: &'static str,
    label: String,
    pitch: String,
    detail: String,
    icon: &'static str,
    /// With every pole: the script hides those that aren't picked.
    rungs: Vec<ShownRung>,
}

#[derive(Serialize)]
struct ShownRung {
    key: &'static str,
    name: String,
    color: &'static str,
    duty: String,
    is_pole: bool,
}

pub async fn show_staff(visit: Visit) -> Result<Response, Failure> {
    let (language, content) = tokio::join!(
        ServerLanguage::of(&visit),
        ServerContent::read(visit.guild_id()),
    );
    let suggested = content
        .roles
        .iter()
        .filter(|role| is_about(&role.name, STAFF_WORDS))
        .take(MOST_SUGGESTED)
        .map(|role| role.id.clone())
        .collect();
    let screen = StaffScreen {
        address: link_to(visit.guild_id(), PATH),
        staff_form: ServerStaff::NAME,
        ladder_form: StaffLadder::NAME,
        frame: Frame::of("staff"),
        listed: StaffRoles::of(content.roles, None),
        suggested,
        structures: STRUCTURES
            .iter()
            .map(|structure| StructureCard::of(structure, language))
            .collect(),
        poles: POLES
            .iter()
            .map(|pole| ShownRung::of(pole, language))
            .collect(),
        usual_poles: USUAL_POLES,
        alerts: ChannelPicker::of(visit.guild_id(), &ALERTS, content.channels),
        said: kept_texts(SAID),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "screen", &screen).await)
}

impl StaffRoles {
    pub fn of(roles: Vec<ServerRole>, made: Option<MadeRoles>) -> Self {
        Self {
            roles,
            none: text("onb_staff_empty"),
            made,
        }
    }
}

impl StructureCard {
    fn of(structure: &Structure, language: ServerLanguage) -> Self {
        let said = |part: &str| text(&format!("obl_{}{part}", structure.key));
        Self {
            key: structure.key,
            label: said(""),
            pitch: said("_pitch"),
            detail: said("_detail"),
            icon: structure.icon,
            rungs: structure
                .rungs()
                .map(|rung| ShownRung::of(rung, language))
                .collect(),
        }
    }
}

impl ShownRung {
    fn of(rung: &Rung, language: ServerLanguage) -> Self {
        Self {
            key: rung.key,
            name: rung.name(language),
            color: rung.color,
            duty: text(rung.duty),
            is_pole: is_pole(rung),
        }
    }
}
