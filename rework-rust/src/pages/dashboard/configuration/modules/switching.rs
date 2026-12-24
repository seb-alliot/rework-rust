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
use base::{bot::relay::Refusal, common::web::response::Failure};
use formulaires::server_modules::{AppliedModules, MODULE_PRESETS, ModuleSwitch};
use guild_core::modules::{presets as sets, switch};
use pages_core::dashboard::shared::{
    answers::refusal_texts,
    forms::htmx_forms::{refused, why_refused},
    page::member_visit::{OwnVisit, Visit},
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
    let answer = match ValidationForm::try_form(sent, &request).await {
        Ok(switch) => {
            let path = format!("{PATH}/{}", urlencoding::encode(&module));
            let body = json!({ "status": switch.status() });
            match visit.send_to_bot(Method::PUT, &path, &body).await {
                Ok(answer) => Ok(answer),
                Err(refusal) => switch::opened_anyway(refusal.status, &module)
                    .ok_or_else(|| refused_by(refusal)),
            }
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
    show_page_again(&engine, &visit, request, &asked, deferred).await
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
    Failure::refused(refusal.status, &refusal_texts::refusal_text(refusal))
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
