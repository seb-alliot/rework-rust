//! The modules turned on and off, one by one or by preset.
use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Asked, PATH, catalog::name_of, show_page_again};
use base_bot::relay::Refusal;
use base_web::response::Failure;
use dashboard_frame::visit::{
    member_visit::{OwnVisit, Visit},
    opened_page::OpenedPage,
};
use forms_server_modules::{AppliedModules, MODULE_PRESETS, ModuleSwitch};
use guild_core::modules::{presets as sets, switch};
use tools::{
    answers::refusal_texts,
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

/// Has the bot switch `module` to `status`, and writes here what it then runs. What to
/// say when the change is put off until later.
async fn switch_to(
    engine: &AEngine,
    visit: &Visit,
    module: &str,
    status: &str,
) -> Result<Option<String>, Failure> {
    let path = format!("{PATH}/{}", urlencoding::encode(module));
    let body = json!({ "status": status });
    let answer = match visit.send_to_bot(Method::PUT, &path, &body).await {
        Ok(answer) => answer,
        Err(refusal) => {
            switch::opened_anyway(refusal.status, module).ok_or_else(|| refused_by(refusal))?
        }
    };
    // Put off until later: the members are told when.
    let at = answer["dissolutionAt"]
        .as_str()
        .filter(|_| answer["pending"] == true)
        .and_then(|at| at.parse::<DateTime<Utc>>().ok());
    let deferred = match at {
        Some(at) => {
            let zone = visit.timezone(engine).await?;
            let date = date_and_time(&at, &zone);
            let told = [("name", &*name_of(module)), ("date", &*date)];
            Some(text_with("mc_toast_disable_deferred", &told))
        }
        None => None,
    };
    switch::record_answer(engine, &visit.member, answer).await?;
    Ok(deferred)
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
    show_page_again(&engine, &visit, request, &asked, None).await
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
    answer.map_err(refused_by)
}

fn refused_by(refusal: Refusal) -> Failure {
    refusal_texts::refused_by_bot(refusal)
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
