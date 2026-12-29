//! The modules turned on and off, one by one or by preset.
use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use super::{Asked, catalog::name_of, show_page_again};
use base_web::response::Failure;
use dashboard_frame::visit::{
    member_visit::{OwnVisit, Visit},
    opened_page::OpenedPage,
};
use forms_server_modules::{AppliedModules, MODULE_PRESETS, ModuleSwitch};
use guild_core::modules::switch::{self, Switched};
use guild_settings::module_presets;
use tools::{
    forms::htmx_forms::{
        check_action, is_from_htmx, leaving_for, refused, why_refused, with_failure_message,
    },
    writing::translated_texts::{date_and_time, text, text_with},
};

/// The texts of the sets of modules, in the order of `MODULE_PRESETS`.
const PRESETS: [(&str, &str); 3] = [
    ("mgmt_preset_general", "mc_preset_general_desc"),
    ("mgmt_preset_gaming", "mc_preset_gaming_desc"),
    ("mgmt_preset_dev", "mc_preset_dev_desc"),
];

/// Turns on a set of modules, once its question is answered.
#[derive(Serialize)]
pub struct PresetButton {
    key: &'static str,
    title: String,
    description: String,
    question: String,
}

/// `POST /modules/{module_id}`: turns the module on or off, with those it
/// needs or that need it.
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
    let switched = match ValidationForm::try_form(sent, &request).await {
        Ok(switch) => switch_to(&engine, &visit, &module, &switch.status()).await,
        Err(form) => Err(why_refused(form.forms())),
    };
    match switched {
        Ok(deferred) => show_page_again(&engine, &visit, request, &asked, deferred).await,
        Err(failure) => {
            let page = asked.address(visit.guild_id());
            Ok(refused(&request, failure, &page).await)
        }
    }
}

/// `POST /modules/{module_id}/{change}`: the same from the page the module is set in,
/// with the menu of its header or the notice in its place. It is opened again: all it
/// shows changes, and its menu with it.
pub async fn switch_module_in_place(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let module = request
        .get_path("module_id")
        .unwrap_or_default()
        .to_string();
    let (status, said) = match request.get_path("change") {
        Some("on") => (ModuleSwitch::ON, "d7_module_enabled"),
        Some("off") => (ModuleSwitch::OFF, "d7_module_disabled"),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    // Any page may hold the button: the one the browser shows.
    let page = OpenedPage::of(&visit, &request, "/");
    let switched = match check_action(&request).await {
        Ok(()) => switch_to(&engine, &visit, &module, status).await,
        Err(failure) => Err(failure),
    };
    let said = match switched {
        Ok(deferred) => deferred.unwrap_or_else(|| text(said)),
        Err(failure) => return Ok(refused(&request, failure, &page.address()).await),
    };
    if !is_from_htmx(&request.headers) {
        return Ok(page.again(&request, &said).await);
    }
    let answer = leaving_for(&request, &page.address());
    Ok(with_failure_message(answer, &said))
}

/// Switches `module` to `status`. What to say when the change is put off until later.
async fn switch_to(
    engine: &AEngine,
    visit: &Visit,
    module: &str,
    status: &str,
) -> Result<Option<String>, Failure> {
    match switch::switch(engine, &visit.member, module, status).await? {
        Switched::Now(_) => Ok(None),
        // The members are told when.
        Switched::Later { module_key, at } => {
            let zone = visit.timezone(engine).await?;
            let date = date_and_time(&at.and_utc(), &zone);
            let told = [("name", &*name_of(module_key)), ("date", &*date)];
            Ok(Some(text_with("mc_toast_disable_deferred", &told)))
        }
    }
}

/// `POST /module-presets`: turns a set of modules on.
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
    show_page_again(&engine, &visit, request, &asked, None).await
}

/// Turns on the set of modules `request` names. The management center sends it too.
pub async fn apply_sent_preset(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
) -> Result<(), Failure> {
    let sent = request.form::<AppliedModules>(AppliedModules::NAME);
    match ValidationForm::try_form(sent, request).await {
        Ok(applied) => module_presets::apply(engine, &visit.member, &applied.preset()).await,
        Err(form) => Err(why_refused(form.forms())),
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
