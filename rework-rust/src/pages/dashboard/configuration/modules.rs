//! `/dashboard/{guild_id}/modules`: what the bot runs on the server, by
//! category. The search, the filter and the module being read are in the address.
use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    success,
};

use crate::common::{format::without_accents, response::Failure};
use crate::formulaires::server_modules::{AppliedModules, MODULE_PRESETS, ModuleSwitch};
use crate::guild::modules::{presets as sets, switch};
use crate::pages::dashboard::{
    layout::page_frame::{self, ModuleState, Overview},
    shared::{
        htmx_forms::{is_from_htmx, refused, saying, why_refused},
        icon_names::icon_of,
        measures::PageTab,
        member_visit::{OwnVisit, Visit, render_page},
        page_links::{home_of, link_to},
        refusal_texts,
        translated_texts::{Texts, date_and_time, text, text_with, texts},
    },
};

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

/// The categories in their order (`MODULE_CATEGORIES` of `packages/contracts`):
/// their key, name and description.
const CATEGORIES: [(&str, &str, &str); 7] = [
    (CORE, "mc_cat_core_label", "mc_cat_core_desc"),
    (
        "moderation",
        "mc_cat_moderation_label",
        "mc_cat_moderation_desc",
    ),
    ("staff", "mc_cat_staff_label", "mc_cat_staff_desc"),
    (
        "community",
        "mc_cat_community_label",
        "mc_cat_community_desc",
    ),
    ("content", "mc_cat_content_label", "mc_cat_content_desc"),
    (
        "integrations",
        "mc_cat_integrations_label",
        "mc_cat_integrations_desc",
    ),
    (
        "cross_server",
        "mc_cat_cross_server_label",
        "mc_cat_cross_server_desc",
    ),
];

/// The texts of the sets of modules, in the order of `MODULE_PRESETS`.
const PRESETS: [(&str, &str); 3] = [
    ("mgmt_preset_general", "mc_preset_general_desc"),
    ("mgmt_preset_gaming", "mc_preset_gaming_desc"),
    ("mgmt_preset_dev", "mc_preset_dev_desc"),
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

#[derive(Serialize)]
struct Counted {
    #[serde(flatten)]
    link: PageTab,
    count: usize,
}

#[derive(Serialize)]
struct Group {
    is_core: bool,
    is_open: bool,
    title: String,
    description: String,
    count: String,
    modules: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    name: String,
    /// Its description, or why it doesn't run.
    detail: String,
    icon: String,
    href: String,
    settings: Option<String>,
    is_on: bool,
    is_blocked: bool,
    /// The plan that opens it.
    plan: Option<String>,
    switch: Option<Switch>,
}

/// The switch of a module that can be turned off.
#[derive(Serialize)]
struct Switch {
    /// Where it is sent, and what it asks.
    address: String,
    status: &'static str,
    label: String,
    is_on: bool,
    may_use: bool,
    /// Asked before turning off the modules that need this one.
    question: Option<String>,
}

/// The module whose name was clicked.
#[derive(Serialize)]
struct Opened {
    #[serde(flatten)]
    row: Row,
    key: String,
    description: String,
    state: String,
    state_detail: String,
    requires: Vec<Linked>,
    dependents: Vec<Linked>,
    /// Where the rights of its roles are set, for who may.
    rights: Option<String>,
}

#[derive(Serialize)]
struct Linked {
    name: String,
    href: String,
    is_on: bool,
}

/// Turns on a set of modules, once its question is answered.
#[derive(Serialize)]
pub struct PresetButton {
    key: &'static str,
    title: String,
    description: String,
    question: String,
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

/// `POST /modules/{module_id}`: the bot turns the module on or off, with those it
/// needs or that need it. Its access is the bot's to check: whoever may configure
/// the module may.
pub async fn switch_module(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let module = request
        .get_path("module_id")
        .unwrap_or_default()
        .to_string();
    let sent = request.form::<ModuleSwitch>(ModuleSwitch::NAME);
    let answer = match ValidationForm::try_form(sent, &request).await {
        Ok(switch) => {
            let path = format!("{PATH}/{}", urlencoding::encode(&module));
            let body = json!({ "status": switch.status() });
            sent_to_bot(&visit, Method::PUT, &path, &body).await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let answer = match answer {
        Ok(answer) => answer,
        Err(failure) => {
            let page = asked.address(visit.guild_id());
            return Ok(refused(&request, failure, &page).await);
        }
    };
    // Put off until later: the members are told when.
    let at = answer["dissolutionAt"]
        .as_str()
        .filter(|_| answer["pending"] == true)
        .and_then(|at| at.parse::<DateTime<Utc>>().ok());
    let deferred = match at {
        Some(at) => {
            let zone = visit.timezone(&engine).await?;
            let date = date_and_time(&at, &zone);
            let told = [("name", &*name_of(&module)), ("date", &*date)];
            Some(text_with("mc_toast_disable_deferred", &told))
        }
        None => None,
    };
    switch::record_answer(&engine, &visit.member, answer).await?;
    done(&engine, &visit, request, &asked, deferred).await
}

/// `POST /module-presets`: the bot turns a set of modules on.
pub async fn apply_modules(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    if let Err(failure) = apply_sent_preset(&engine, &visit, &request).await {
        let page = asked.address(visit.guild_id());
        return Ok(refused(&request, failure, &page).await);
    }
    done(&engine, &visit, request, &asked, None).await
}

/// Has the bot turn on the set of modules `request` names, and writes here those it
/// then runs. The management center sends it too.
pub async fn apply_sent_preset(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
) -> Result<(), Failure> {
    let sent = request.form::<AppliedModules>(AppliedModules::NAME);
    let body = match ValidationForm::try_form(sent, request).await {
        Ok(applied) => json!({ "presetKey": applied.preset() }),
        Err(form) => return Err(why_refused(form.forms())),
    };
    sent_to_bot(visit, Method::POST, "/presets", &body).await?;
    match visit.ask_bot_to_work::<sets::Applied>("/state").await {
        Some(applied) => sets::record(engine, &visit.member, applied).await?,
        None => tracing::error!("modules illisibles après un préréglage"),
    }
    Ok(())
}

async fn sent_to_bot(
    visit: &Visit,
    method: Method,
    path: &str,
    body: &Value,
) -> Result<Value, Failure> {
    let answer = visit.send_to_bot(method, path, body).await;
    answer.map_err(|refusal| Failure::refused(refusal.status, &refusal_texts::why(refusal)))
}

/// The modules as they are then, with what there is to say.
async fn done(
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
        Some(said) => saying(part, &said),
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

struct Catalog<'a> {
    guild_id: &'a str,
    state: &'a Overview,
    asked: &'a Asked,
    is_admin: bool,
}

impl Catalog<'_> {
    /// The page's address, for a filter and a module.
    fn address(&self, status: &str, module: &str) -> String {
        with_query(link_to(self.guild_id, PATH), &self.asked.q, status, module)
    }

    fn filters(&self) -> Vec<Counted> {
        let modules = &self.state.modules;
        let picked = self.picked();
        let link = |label: &str, value: &str, active, count| Counted {
            link: PageTab {
                label: text(label),
                icon: "",
                href: self.address(value, ""),
                active,
            },
            count,
        };
        let mut filters = vec![link("mc_filter_all", "", picked.is_none(), modules.len())];
        for (status, value, label) in Status::ALL {
            let count = modules
                .iter()
                .filter(|module| Status::of(module) == status)
                .count();
            if status != Status::Locked || count > 0 {
                filters.push(link(label, value, picked == Some(status), count));
            }
        }
        filters
    }

    fn picked(&self) -> Option<Status> {
        Status::ALL
            .into_iter()
            .find(|(_, value, _)| *value == self.asked.status)
            .map(|(status, ..)| status)
    }

    fn groups(&self) -> Vec<Group> {
        let picked = self.picked();
        let searched = without_accents(self.asked.q.trim());
        let is_found = |module: &&ModuleState| {
            picked.is_none_or(|status| Status::of(module) == status)
                && without_accents(&format!(
                    "{} {} {}",
                    name_of(&module.id),
                    description_of(&module.id),
                    module.id,
                ))
                .contains(&searched)
        };
        CATEGORIES
            .iter()
            .filter_map(|(key, name, description)| {
                let of_category = || self.state.modules.iter().filter(|m| m.category == *key);
                let found: Vec<_> = of_category().filter(is_found).collect();
                if found.is_empty() {
                    return None;
                }
                let is_core = *key == CORE;
                let active = found.iter().filter(|module| module.is_on()).count();
                Some(Group {
                    is_core,
                    // Nothing to turn off there: folded until something is searched.
                    is_open: !is_core || !searched.is_empty() || picked.is_some(),
                    title: if is_core {
                        let count = of_category().count().to_string();
                        text_with("mc_core_summary", &[("count", &count)])
                    } else {
                        text(name)
                    },
                    description: text(if is_core {
                        "mc_core_summary_desc"
                    } else {
                        description
                    }),
                    count: text_with(
                        "mc_group_active_count",
                        &[
                            ("active", &active.to_string()),
                            ("total", &found.len().to_string()),
                        ],
                    ),
                    modules: found.into_iter().map(|module| self.row(module)).collect(),
                })
            })
            .collect()
    }

    fn row(&self, module: &ModuleState) -> Row {
        let status = Status::of(module);
        let plan = module.locked_by_plan.then(|| plan_name(module));
        Row {
            name: name_of(&module.id),
            detail: match (status, &plan) {
                (Status::Locked, Some(plan)) => text_with("mc_row_in_plan", &[("plan", plan)]),
                (Status::Blocked, _) => waits_for(module),
                _ => description_of(&module.id),
            },
            icon: icon_of(&module.icon),
            href: self.address(&self.asked.status, &module.id),
            settings: module
                .settings_path
                .as_deref()
                .filter(|_| module.is_on())
                .map(|path| link_to(self.guild_id, path)),
            is_on: module.is_on(),
            is_blocked: status == Status::Blocked,
            switch: (!module.is_fixed && plan.is_none()).then(|| self.switch(module)),
            plan,
        }
    }

    fn switch(&self, module: &ModuleState) -> Switch {
        let name = name_of(&module.id);
        let stopped: Vec<_> = module
            .dependents
            .iter()
            .filter(|key| self.find(key).is_some_and(ModuleState::is_on))
            .map(|key| name_of(key))
            .collect();
        Switch {
            address: self
                .asked
                .address_of(self.guild_id, &format!("{PATH}/{}", module.id)),
            status: if module.is_on() {
                ModuleSwitch::OFF
            } else {
                ModuleSwitch::ON
            },
            label: text_with("mc_toggle_aria", &[("name", &name)]),
            is_on: module.is_on(),
            may_use: self.may_configure(&module.id),
            question: (module.is_on() && !stopped.is_empty()).then(|| {
                format!(
                    "{}\n\n{}",
                    text_with("mc_confirm_disable_title", &[("name", &name)]),
                    text_with("mc_confirm_disable_desc", &[("list", &stopped.join(", "))]),
                )
            }),
        }
    }

    fn may_configure(&self, key: &str) -> bool {
        self.is_admin || self.state.may_configure("modules") || self.state.may_configure(key)
    }

    fn find(&self, key: &str) -> Option<&ModuleState> {
        self.state.modules.iter().find(|module| module.id == key)
    }

    fn open(&self, key: &str) -> Option<Opened> {
        let module = self.find(key)?;
        let row = self.row(module);
        let linked = |keys: &[String]| {
            keys.iter()
                .map(|key| Linked {
                    name: name_of(key),
                    href: self.address(&self.asked.status, key),
                    is_on: self.find(key).is_some_and(ModuleState::is_on),
                })
                .collect()
        };
        let (state, state_detail) = match (&row.plan, Status::of(module)) {
            (Some(plan), _) => (
                text_with("mc_state_plan", &[("plan", plan)]),
                text("mc_state_plan_desc"),
            ),
            _ if module.is_fixed => (text("mc_state_always_active"), text("mc_state_core_desc")),
            (_, Status::Blocked) => (text("mc_state_inactive"), waits_for(module)),
            _ if module.is_on() => (text("mc_state_active"), text("mc_state_active_desc")),
            _ => (text("mc_state_inactive"), text("mc_state_inactive_desc")),
        };
        Some(Opened {
            key: module.id.clone(),
            description: description_of(&module.id),
            state,
            state_detail,
            requires: linked(&module.requires),
            dependents: linked(&module.dependents),
            rights: (self.is_admin && !module.is_fixed).then(|| {
                let rights = format!("/management/acces?feature={}", module.id);
                link_to(self.guild_id, &rights)
            }),
            row,
        })
    }
}

/// `title`, with its `{preset}`, and `detail`: the texts of the question.
pub fn presets(title: &str, detail: &str) -> Vec<PresetButton> {
    MODULE_PRESETS
        .into_iter()
        .zip(PRESETS)
        .map(|(key, (name, description))| {
            let name = text(name);
            PresetButton {
                key,
                description: text(description),
                question: format!(
                    "{}\n\n{}",
                    text_with(title, &[("preset", &name)]),
                    text(detail),
                ),
                title: name,
            }
        })
        .collect()
}

pub fn name_of(key: &str) -> String {
    text(&format!("mod_{key}_name"))
}

fn description_of(key: &str) -> String {
    text(&format!("mod_{key}_desc"))
}

fn waits_for(module: &ModuleState) -> String {
    let names: Vec<_> = module.blocked_by.iter().map(|key| name_of(key)).collect();
    text_with("mc_state_blocked_desc", &[("list", &names.join(", "))])
}

/// The names of the plans aren't translated.
fn plan_name(module: &ModuleState) -> String {
    match module.required_plan.as_deref() {
        None | Some("") => text("mc_plan_paid"),
        Some("CUSTOM") => text("mc_plan_custom"),
        Some(plan) => {
            let mut letters = plan.chars();
            letters
                .next()
                .into_iter()
                .chain(letters.flat_map(char::to_lowercase))
                .collect()
        }
    }
}
