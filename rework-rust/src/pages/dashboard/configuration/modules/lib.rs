//! `/dashboard/{guild_id}/modules`: what the bot runs on the server, by
//! category. The search, the filter and the module being read are in the address.
mod catalog;
mod opened_module;
mod routes;
mod switching;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*, success,
};

use base::common::web::response::Failure;
use catalog::{Catalog, Counted, Group};
use formulaires::server_modules::{AppliedModules, ModuleSwitch};
use opened_module::Opened;
use pages_core::dashboard::{
    layout::page_frame::{self, ModuleState},
    shared::{
        forms::htmx_forms::{is_from_htmx, with_failure_message},
        page::{
            member_visit::{Visit, render_page},
            page_links::{home_of, link_to},
        },
        writing::translated_texts::{Texts, texts},
    },
};
use switching::{apply_modules, switch_module};

pub use catalog::name_of;
pub use routes::routes;
pub use switching::{PresetButton, apply_sent_preset, presets};

const TEMPLATE: &str = "pages/dashboard/configuration/modules.html";

/// What the filters and the switches change, for htmx.
const PART: &str = "pages/dashboard/configuration/_modules_content.html";

const PATH: &str = "/modules";

const CORE: &str = "core";

const TEXTS: &[&str] = &[
    "common_reason_no_permission",
    "mc_apply",
    "mc_badge_blocked",
    "mc_close",
    "mc_configure",
    "mc_confirm_disable_label",
    "mc_create_server",
    "mc_dep_inactive",
    "mc_empty",
    "mc_intro",
    "mc_open_settings",
    "mc_presets_desc",
    "mc_presets_title",
    "mc_requires",
    "mc_role_access_desc",
    "mc_role_access_title",
    "mc_search_label",
    "mc_search_placeholder",
    "mc_see_plans",
    "mc_stops_with",
    "mc_title",
    "mc_unlock",
];

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    q: String,
    status: String,
    module: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Status {
    On,
    Off,
    /// Turned on, but waiting for a module it needs.
    Blocked,
    /// Not in the server's plan.
    Locked,
}

impl Status {
    const ALL: [(Self, &str, &str); 4] = [
        (Self::On, "active", "mc_filter_active"),
        (Self::Off, "inactive", "mc_filter_inactive"),
        (Self::Blocked, "blocked", "mc_filter_blocked"),
        (Self::Locked, "locked", "mc_filter_locked"),
    ];

    fn of(module: &ModuleState) -> Self {
        if module.locked_by_plan {
            Self::Locked
        } else if !module.blocked_by.is_empty() {
            Self::Blocked
        } else if module.is_on() {
            Self::On
        } else {
            Self::Off
        }
    }
}

/// What `pages/dashboard/configuration/modules.html` shows.
#[derive(Serialize)]
struct ModulesPage {
    search: String,
    status: String,
    filters: Vec<Counted>,
    groups: Vec<Group>,
    opened: Option<Opened>,
    presets: Vec<PresetButton>,
    may_apply: bool,
    switches: ModuleSwitch,
    applies: AppliedModules,
    /// Where a set of modules is applied.
    apply: String,
    address: String,
    plans: String,
    structure: String,
    text: Texts,
}

pub async fn modules(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, &asked).await
}

/// The modules as they are then, with what there is to say.
async fn show_page_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
    said: Option<String>,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        if let Some(said) = said {
            success!(request.notices => said);
        }
        return Ok(Redirect::to(&asked.address(visit.guild_id())).into_response());
    }
    let part = show(engine, visit, request, asked).await?;
    Ok(match said {
        Some(said) => with_failure_message(part, &said),
        None => part,
    })
}

/// The page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
) -> Result<Response, Failure> {
    let Some((shell, state)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let is_admin = visit.member.access.can_manage_settings();
    let catalog = Catalog {
        guild_id: id,
        state: &state,
        asked,
        is_admin,
    };
    let page = ModulesPage {
        search: asked.q.clone(),
        status: asked.status.clone(),
        filters: catalog.filters(),
        groups: catalog.groups(),
        opened: asked.module.as_deref().and_then(|key| catalog.open(key)),
        presets: presets("mc_preset_confirm_title", "mc_preset_confirm_desc"),
        may_apply: is_admin || state.may_configure("modules") && state.may_configure("commands"),
        switches: request.form(ModuleSwitch::NAME),
        applies: request.form(AppliedModules::NAME),
        apply: asked.address_of(id, "/module-presets"),
        address: link_to(id, PATH),
        plans: link_to(id, "/billing"),
        structure: link_to(id, "/setup#structure"),
        text: texts(TEXTS),
    };
    if is_from_htmx(&request.headers) {
        return Ok(render_page(request, PART, None, "modules", &page));
    }
    Ok(render_page(
        request,
        TEMPLATE,
        Some(&shell),
        "modules",
        &page,
    ))
}

impl Asked {
    /// The page as it was asked.
    fn address(&self, guild_id: &str) -> String {
        self.address_of(guild_id, PATH)
    }

    /// `path` of the server, which answers the page as it was asked.
    fn address_of(&self, guild_id: &str, path: &str) -> String {
        let module = self.module.as_deref().unwrap_or_default();
        with_query(
            format!("{}{path}", home_of(guild_id)),
            &self.q,
            &self.status,
            module,
        )
    }
}

fn with_query(address: String, search: &str, status: &str, module: &str) -> String {
    let asked: Vec<_> = [("q", search), ("status", status), ("module", module)]
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| format!("{name}={}", urlencoding::encode(value)))
        .collect();
    if asked.is_empty() {
        address
    } else {
        format!("{address}?{}", asked.join("&"))
    }
}
