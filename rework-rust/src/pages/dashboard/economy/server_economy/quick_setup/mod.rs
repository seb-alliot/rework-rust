//! `/dashboard/{guild_id}/economy-setup`: a pace sets the daily earnings, their
//! delay, the energy and the work at once, as `EconomyQuickSetup.svelte` and
//! `EconomyPresetPicker.svelte`. Only those eleven fields are written: the rest
//! of the economy doesn't depend on it.
mod paces;
mod tiles;

use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::{MODULE, answer::Saved};
use base::common::web::response::Failure;
use guild_economy as economy;
use paces::PRESETS;
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        answers::route_answers::read_answer,
        forms::htmx_forms::is_from_htmx,
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, texts},
    },
};
use tiles::{Setup, setup_of};

const TEMPLATE: &str = "pages/dashboard/economy/quick_setup.html";

/// What picking a pace changes, for htmx.
const PART: &str = "pages/dashboard/economy/_quick_setup_content.html";

pub const PATH: &str = "/economy-setup";

const TEXTS: &[&str] = &[
    "common_cancel",
    "common_reason_no_changes",
    "common_reason_no_permission",
    "eco_config_load_failed",
    "eco_preset_calm_desc",
    "eco_preset_calm_name",
    "eco_preset_custom_desc",
    "eco_preset_custom_name",
    "eco_preset_generous_desc",
    "eco_preset_generous_name",
    "eco_preset_standard_desc",
    "eco_preset_standard_name",
    "eco_presets_active",
    "eco_presets_already_saved",
    "eco_presets_desc",
    "eco_presets_module_off",
    "eco_presets_open_advanced",
    "eco_presets_recommended",
    "eco_presets_save",
    "eco_presets_save_hint",
    "eco_presets_selected",
    "eco_presets_tile_cooldown",
    "eco_presets_tile_daily",
    "eco_presets_tile_energy",
    "eco_presets_tile_per_day",
    "eco_presets_title",
    "eco_quick_setup_desc",
    "eco_quick_setup_title",
    "mp_module_off_title",
    "nav_modules",
];

#[derive(Serialize)]
struct QuickSetupPage {
    is_off: bool,
    modules: String,
    address: String,
    may_manage: bool,
    /// `None` when the bot doesn't answer.
    setup: Option<Setup>,
    text: Texts,
}

/// What choosing the pace `id` writes; `None` for one that isn't there.
pub fn values_of(id: Option<&str>) -> Option<Value> {
    let (.., pace) = PRESETS.iter().find(|(known, ..)| Some(*known) == id)?;
    let values = pace.fields().into_iter();
    let values: Map<_, _> = values
        .map(|(name, value)| (name.to_string(), json!(value)))
        .collect();
    Some(Value::Object(values))
}

pub async fn quick_setup(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    show(&engine, &visit, request).await
}

/// The whole page, or its part for htmx.
pub async fn show(engine: &AEngine, visit: &Visit, request: Page) -> Result<Response, Failure> {
    let (shell, answer) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<Saved>(economy::game_settings::settings::read(
            visit.engine(),
            visit.member.clone()
        )),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let setup = answer
        .filter(|_| !is_off)
        .map(|Saved { config }| setup_of(&config, &link_to(id, "/economy")));
    let page = QuickSetupPage {
        is_off,
        modules: link_to(id, "/modules"),
        address: link_to(id, PATH),
        may_manage,
        setup,
        text: texts(TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "quick_setup", &page))
}
