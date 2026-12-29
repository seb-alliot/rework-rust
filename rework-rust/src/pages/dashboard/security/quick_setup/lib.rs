//! `/dashboard/{guild_id}/security/quick-setup`: the protection levels, which
//! set the AutoMod filters and the anti-raid thresholds at once, as
//! `SecurityQuickSetup.svelte` and `AutomodPresetPicker.svelte`. A level only
//! writes its own fields (`AUTOMOD_PRESETS` of `@kotbo/shared`), the others stay
//! as they are.
mod levels;
mod routes;
mod tiles;

use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value},
        *,
    },
};

use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    security::answers::{blank, show_page_again},
    visit::member_visit::{OwnVisit, Visit, render_page},
};
use forms_protection_level::ProtectionLevel;
use guild_automod as automod;
use guild_core::access::Own;
use guild_raid_protection as raid_protection;
use tiles::{Setup, setup_of};
use tools::{
    answers::route_answers::read_answer,
    forms::{
        htmx_forms::{is_from_htmx, refused, saved_form, saying_failed, why_refused},
        htmx_places::page_again,
    },
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

use levels::LEVELS;
pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/security/quick_setup.html";

/// The levels, which their form brings back.
const PARTS: &str = "pages/dashboard/security/_quick_setup.html";

const PATH: &str = "/security/quick-setup";

const MODULE: &str = "automod";

const TEXTS: &[&str] = &[
    "am_preset_custom_desc",
    "am_preset_custom_name",
    "am_presets_active",
    "am_presets_already_saved",
    "am_presets_desc",
    "am_presets_open_advanced",
    "am_presets_recommended",
    "am_presets_save",
    "am_presets_save_hint",
    "am_presets_selected",
    "am_presets_tile_filters",
    "am_presets_tile_raid",
    "am_presets_tile_sanction",
    "am_presets_tile_spam",
    "am_presets_title",
    "am_presets_untouched",
    "am_toast_saved",
    "common_cancel",
    "common_reason_no_changes",
    "common_reason_no_permission",
    "nav_security_quick_setup",
    "qsx_desc",
    "sec_quick_setup_title",
    "sec_quick_setup_unavailable",
];

/// `/automod` and `/raid-protection`: their `config`, whole.
#[derive(Deserialize)]
struct Answer {
    config: Option<Map<String, Value>>,
}

#[derive(Serialize)]
struct QuickSetupPage {
    is_off: bool,
    module: PageModule,
    /// This page, where its form is sent.
    here: String,
    may_manage: bool,
    /// `None` when the bot doesn't answer.
    setup: Option<Setup>,
    text: &'static Texts,
}

pub async fn quick_setup(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    show(&engine, &visit, request).await
}

/// `POST /security/quick-setup`: sets the filters and the anti-raid.
pub async fn save_level(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    raid_protection::settings::check_write(&engine.db, &visit.member).await?;
    let page = link_to(visit.guild_id(), PATH);
    let answer = match apply_level(&engine, &visit, &request).await {
        Ok(answer) => answer,
        Err(why) => return Ok(refused(&request, why, &page).await),
    };
    // Saved, but Discord doesn't have it.
    let warning = answer.get("syncWarning").and_then(Value::as_str);
    if !is_from_htmx(&request.headers) {
        if let Some(warning) = warning {
            runique::error!(request.notices => warning);
            return Ok(show_page_again(&request, None, &page).await);
        }
        return Ok(show_page_again(&request, Some("am_toast_saved"), &page).await);
    }
    let parts = show(&engine, &visit, request).await?;
    Ok(match warning {
        Some(warning) => saying_failed(parts, warning),
        None => saved_form(parts),
    })
}

/// The same for the setup of a server, which has a page of its own.
pub async fn write_level(engine: &AEngine, visit: &Visit, request: &Page) -> Result<(), Failure> {
    raid_protection::settings::check_write(&engine.db, &visit.member).await?;
    apply_level(engine, visit, request).await.map(drop)
}

/// Writes the level picked, and gives the filters saved, which the bot copies to
/// Discord's AutoMod.
async fn apply_level(engine: &AEngine, visit: &Visit, request: &Page) -> Result<Value, Failure> {
    let mut form = request.form::<ProtectionLevel>(ProtectionLevel::NAME);
    form.offer(&LEVELS.each_ref().map(|level| level.id));
    let form = match ValidationForm::try_form(form, request).await {
        Ok(form) => form,
        Err(form) => return Err(why_refused(form.forms())),
    };
    let picked = form.level();
    let Some(level) = LEVELS.iter().find(|level| level.id == picked) else {
        return Err(Failure::refused(
            StatusCode::BAD_REQUEST,
            &text("save_failed"),
        ));
    };
    let filters = level.filters.as_object().cloned().unwrap_or_default();
    let answer = automod::filter_changes::change(engine, &visit.member, filters).await?;
    let raid = level.raid.as_object().cloned().unwrap_or_default();
    raid_protection::settings::change(engine, &visit.member, raid).await?;
    Ok(answer)
}

/// The page, or its levels for htmx.
async fn show(engine: &AEngine, visit: &Visit, mut request: Page) -> Result<Response, Failure> {
    let (shell, filters, raid) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        read_answer::<Answer>(automod::filters::read(visit.engine(), visit.member.clone())),
        read_answer::<Answer>(raid_protection::settings::read(
            visit.engine(),
            Own(visit.member.clone())
        )),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    // The bot makes a missing raid config as it reads it; an older one answers
    // `null`, read as empty, as the Svelte page does.
    let setup = filters
        .zip(raid)
        .filter(|_| !is_off)
        .map(|(filters, raid)| {
            setup_of(
                &filters.config.unwrap_or_default(),
                &raid.config.unwrap_or_default(),
                link_to(id, "/security/filters"),
            )
        });
    let page = QuickSetupPage {
        is_off,
        module: PageModule::of(&state, id, MODULE, PATH),
        here: link_to(id, PATH),
        may_manage,
        setup,
        text: kept_texts(TEXTS),
    };
    let form = blank::<ProtectionLevel>(&request, ProtectionLevel::NAME);
    request.context.insert("level_form", &form);
    if shell.is_none() && page.setup.is_none() {
        // The whole page says what can't be read.
        return Ok(page_again());
    }
    let template = if shell.is_some() { TEMPLATE } else { PARTS };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "quick_setup",
        &page,
    ))
}
