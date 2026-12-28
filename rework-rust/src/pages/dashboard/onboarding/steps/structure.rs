//! What the bot is about to lay out on the server, the time it takes to do it, then
//! what was made: three moments of one screen, chosen by `steps/structure.js`.
use runique::prelude::*;

use super::theme::THEMES;
use crate::{PATH, screen_frame::Frame};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use forms_server_settings::ServerLayout;
use tools::{
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/dashboard/onboarding/steps/structure.html";
/// The purposes offered again here.
const PRESETS: [&str; 3] = ["communaute", "gaming", "creation"];

/// What is counted: its name, its text and its icon.
type Counted = (&'static str, &'static str, &'static str);
/// Of the elements the member matched with those of the server.
const MATCHED: [Counted; 4] = [
    ("adopted", "obx_st_adopted", "link"),
    ("created", "obx_st_created", "plus"),
    ("skipped", "obx_st_skipped", "minus"),
    ("modules", "obx_modules", "toggle-right"),
];
/// Of what is made.
const MADE: [Counted; 4] = [
    ("roles", "onb_recap_roles", "shield"),
    ("categories", "onb_recap_categories", "folder"),
    ("channels", "onb_recap_channels", "message-circle"),
    ("modules", "obx_modules", "toggle-right"),
];

const TEXTS: &[&str] = &[
    "obx_bs_done",
    "obx_bs_running",
    "obx_continue",
    "obx_in_progress",
    "obx_mp_linked",
    "obx_skip",
    "obx_st_already_applied",
    "obx_st_apply",
    "obx_st_assembling",
    "obx_st_autodetect_action",
    "obx_st_autodetect_desc",
    "obx_st_autodetect_done",
    "obx_st_blocked",
    "obx_st_building",
    "obx_st_building_desc",
    "obx_st_built",
    "obx_st_detail",
    "obx_st_lead_new",
    "obx_st_linked",
    "obx_st_present",
    "obx_st_presets_label",
    "obx_st_title_new",
];

/// What `steps/structure.js` says.
const SAID: &[&str] = &[
    "obx_apply",
    "obx_st_apply",
    "obx_st_autodetect_title",
    "obx_st_complete",
    "obx_st_lead_existing",
    "obx_st_lead_mapped",
    "obx_st_lead_new",
    "obx_st_title_existing",
    "obx_st_title_mapped",
    "obx_st_title_new",
    "onb_structure_save_failed",
];

#[derive(Serialize)]
struct StructureScreen {
    address: String,
    /// The name of the form that lays it out.
    layout_form: &'static str,
    frame: Frame,
    presets: Vec<Preset>,
    matched: Vec<Figure>,
    made: Vec<Figure>,
    said: &'static Texts,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Preset {
    key: &'static str,
    label: String,
    icon: &'static str,
}

/// A number written by the script under `name`.
#[derive(Serialize)]
struct Figure {
    name: &'static str,
    label: String,
    icon: &'static str,
}

pub async fn show_structure(visit: Visit) -> Result<Response, Failure> {
    let screen = StructureScreen {
        address: link_to(visit.guild_id(), PATH),
        layout_form: ServerLayout::NAME,
        frame: Frame::of("structure"),
        presets: THEMES
            .into_iter()
            .filter(|(key, ..)| PRESETS.contains(key))
            .map(|(key, label, _, icon)| Preset {
                key,
                label: text(label),
                icon,
            })
            .collect(),
        matched: MATCHED.into_iter().map(Figure::of).collect(),
        made: MADE.into_iter().map(Figure::of).collect(),
        said: kept_texts(SAID),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "screen", &screen).await)
}

impl Figure {
    fn of((name, label, icon): Counted) -> Self {
        Self {
            name,
            label: text(label),
            icon,
        }
    }
}
