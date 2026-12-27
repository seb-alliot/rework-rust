//! The templates of the announcements.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    serde::de::IgnoredAny,
};

use super::{
    answer,
    contests::{lasts, window_in},
    free_name, has_name,
    settings::look_of_the_bot,
};
use crate::saved::Templates;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    community::bot_deeds::refused_by,
    visit::member_visit::{OwnVisit, Visit},
};
use guild_core::access::Own;
use guild_giveaways::{formulaires::LOOK, templates};
use tools::{
    answers::route_answers::{path_with, read_answer, read_answer_or_why},
    forms::htmx_forms::check_action,
    writing::translated_texts::text,
};

pub(super) const TEMPLATE_CHANGED: &str = "api_ok_update_giveaway_template";

/// `POST /giveaways/templates/add`
pub async fn add_template(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = keep_template(&engine, &visit, &request, None).await?;
    let written = written.map(|_| vec!["api_ok_create_giveaway_template"]);
    let said = text("giv_tpl_success_create");
    answer(&engine, &visit, request, written, &said).await
}

/// `POST /giveaways/templates/{template_id}/change`
pub async fn change_template(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = request
        .get_path("template_id")
        .unwrap_or_default()
        .to_string();
    let written = keep_template(&engine, &visit, &request, Some(&id)).await?;
    let written = written.map(|_| vec![TEMPLATE_CHANGED]);
    let said = text("giv_tpl_success_update");
    answer(&engine, &visit, request, written, &said).await
}

/// `POST /giveaways/templates/{template_id}/remove`
pub async fn remove_template(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("template_id").unwrap_or_default();
    let written = read_answer_or_why::<IgnoredAny>(async {
        let named = path_with("template_id", id)?;
        templates::remove(visit.engine(), Own(visit.member.clone()), named).await
    })
    .await
    .map(|_| Vec::new())
    .map_err(refused_by);
    let said = text("giv_tpl_success_delete");
    answer(&engine, &visit, request, written, &said).await
}

async fn keep_template(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    changed: Option<&str>,
) -> Result<Result<(), Failure>, Failure> {
    let window = match window_in(request).await {
        Ok(window) => window,
        Err(failure) => return Ok(Err(failure)),
    };
    let minutes = lasts(engine, visit, &window).await?;
    let name = match window.name() {
        "" => free_name("giv_tpl_name_default", &all_templates(visit).await),
        name => name.to_string(),
    };
    let template = window.template(&name, minutes, &look_of_the_bot(visit).await);
    Ok(write_template(visit, changed, template).await)
}

async fn write_template(
    visit: &Visit,
    changed: Option<&str>,
    template: Value,
) -> Result<(), Failure> {
    let member = || Own(visit.member.clone());
    let sent = JsonBody(template);
    let written = match changed {
        Some(id) => {
            read_answer_or_why::<IgnoredAny>(async {
                let named = path_with("template_id", id)?;
                templates::change(visit.engine(), member(), named, sent).await
            })
            .await
        }
        None => {
            read_answer_or_why::<IgnoredAny>(templates::add(visit.engine(), member(), sent)).await
        }
    };
    written.map(drop).map_err(refused_by)
}

async fn all_templates(visit: &Visit) -> Vec<Value> {
    let read = templates::read(visit.engine(), visit.member.clone());
    let answer = read_answer::<Templates>(read).await;
    answer.map_or_else(Vec::new, |answer| answer.templates)
}

/// The template that goes with saved settings. It keeps the look just written and
/// nothing else: prize, duration and winners stay to set. The one already there is
/// rewritten and not doubled. Says which was done.
pub(super) async fn keep_twin(
    visit: &Visit,
    preset: &Value,
    settings: &Value,
) -> Result<&'static str, Failure> {
    let templates = all_templates(visit).await;
    let name = preset["name"].as_str().unwrap_or_default();
    // A template of that name no saved settings point to yet is taken over: saving
    // would fail on a name already taken. The twin of other saved settings stays theirs.
    let existing = template_of_preset(&templates, preset["id"].as_str()).or_else(|| {
        let mut free = templates.iter();
        free.find(|template| template["presetId"].is_null() && has_name(template, name))
    });
    let had = |key: &str| existing.map_or(&Value::Null, |template| &template[key]);
    let or = |key: &str, usual: Value| match had(key) {
        Value::Null => usual,
        had => had.clone(),
    };
    let prize = had("prize").as_str().filter(|prize| !prize.is_empty());
    let prize = prize.map_or_else(|| text("giv_tpl_config_prize"), str::to_string);
    let look = LOOK.iter().map(|name| {
        let value = match &settings[*name] {
            Value::Null => json!(""),
            value => value.clone(),
        };
        (ToString::to_string(&name), value)
    });
    let template = json!({
        "name": name,
        "presetId": preset["id"],
        "prize": prize,
        "description": had("description"),
        "winnerCount": or("winnerCount", json!(1)),
        "durationMinutes": or("durationMinutes", json!(1_440)),
        "channelId": or("channelId", settings["defaultChannelId"].clone()),
        "rpgXp": or("rpgXp", json!(0)),
        "rpgCoins": or("rpgCoins", json!(0)),
        "rpgItemId": had("rpgItemId"),
        "needValidation": or("needValidation", json!(false)),
        "ignoreBonuses": or("ignoreBonuses", json!(false)),
        "styleOverrides": Value::Object(look.collect()),
    });
    let existing = existing.and_then(|template| template["id"].as_str());
    write_template(visit, existing, template).await?;
    Ok(if existing.is_some() {
        TEMPLATE_CHANGED
    } else {
        "api_ok_create_giveaway_template"
    })
}

/// Whether the template of renamed saved settings followed: not when another has that
/// name.
pub(super) async fn rename_twin(visit: &Visit, preset_id: &str, name: &str) -> bool {
    let templates = all_templates(visit).await;
    let Some(twin) = template_of_preset(&templates, Some(preset_id)) else {
        return false;
    };
    let is_taken = templates
        .iter()
        .any(|template| template["id"] != twin["id"] && has_name(template, name));
    let Some(id) = twin["id"].as_str().filter(|_| !is_taken) else {
        return false;
    };
    let mut renamed = twin.clone();
    renamed["name"] = json!(name);
    // The settings are renamed already: refused, the template keeps its name.
    write_template(visit, Some(id), renamed).await.is_ok()
}

fn template_of_preset<'a>(templates: &'a [Value], preset_id: Option<&str>) -> Option<&'a Value> {
    let preset_id = preset_id?;
    templates
        .iter()
        .find(|template| template["presetId"].as_str() == Some(preset_id))
}
