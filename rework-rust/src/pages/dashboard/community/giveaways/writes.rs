//! What the page changes. The bot launches, draws and deletes the contests, and saves
//! the settings, which rewrite the announcements already on Discord; the templates and
//! the saved settings are written here.
use chrono_tz::Tz;
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    Bonus, PATH,
    known::settings_in,
    saved::{Presets, SavedSettings, Templates},
    show,
};
use crate::{
    common::{request::JsonBody, response::Failure},
    formulaires::giveaways::{ContestSettings, ContestWindow, Ending, LOOK, renamed_field},
    guild::{
        access::Own,
        giveaways::{saved_settings, settings, templates},
    },
    pages::dashboard::{
        community::bot_deeds::{ask_bot, refused_by},
        shared::{
            form_choices,
            htmx_forms::{check_action, is_from_htmx, refused, telling_in_page, why_refused},
            member_visit::{OwnVisit, Visit, render_page},
            opened_page::OpenedPage,
            route_answers::{path_with, read_answer, read_answer_or_why},
            translated_texts::{Texts, text, text_with, texts},
        },
        staff::planning::clock::Clock,
    },
};

const BONUS_LINE: &str = "pages/dashboard/community/_giveaway_bonus_line.html";
/// The weight a role starts with.
const FIRST_WEIGHT: i64 = 2;
// What the notifications say beside the page itself.
const SETTINGS_SAVED: &str = "api_ok_update_giveaway_config";
const PRESET_ADDED: &str = "api_ok_create_giveaway_config_preset";
const PRESET_CHANGED: &str = "api_ok_update_giveaway_config_preset";
const TEMPLATE_CHANGED: &str = "api_ok_update_giveaway_template";

/// `POST /giveaways/contests/launch`
pub async fn launch(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match window_in(&request).await {
        Ok(window) => {
            let minutes = lasts(&engine, &visit, &window).await?;
            let contest = window.contest(minutes, &look_of_the_bot(&visit).await);
            let launched = ask_bot(&visit, Method::POST, PATH, &contest).await;
            launched.map(|_| vec!["api_ok_create_giveaway"])
        }
        Err(failure) => Err(failure),
    };
    let said = text("e8_giveaways_success_create");
    answer(&engine, &visit, request, written, &said).await
}

/// `POST /giveaways/contests/{contest_id}/{deed}`: `end`, `reroll` or `delete`.
pub async fn change_contest(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = urlencoding::encode(request.get_path("contest_id").unwrap_or_default()).into_owned();
    let (method, path, said) = match request.get_path("deed") {
        Some("end") => (
            Method::POST,
            format!("{PATH}/{id}/end"),
            "e8_giveaways_success_end",
        ),
        Some("reroll") => (
            Method::POST,
            format!("{PATH}/{id}/reroll"),
            "e8_giveaways_success_reroll",
        ),
        Some("delete") => (
            Method::DELETE,
            format!("{PATH}/{id}"),
            "e8_giveaways_success_delete",
        ),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let written = ask_bot(&visit, method, &path, &json!({})).await;
    let written = written.map(|_| Vec::new());
    answer(&engine, &visit, request, written, &text(said)).await
}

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
    let written = read_answer_or_why::<Value>(async {
        let named = path_with("template_id", id)?;
        templates::remove(visit.engine(), Own(visit.member.clone()), named).await
    })
    .await
    .map(|_| Vec::new())
    .map_err(refused_by);
    let said = text("giv_tpl_success_delete");
    answer(&engine, &visit, request, written, &said).await
}

/// `GET /giveaways/bonus/new?bonusRoleToAdd=`: one more role with more chances.
pub async fn new_bonus(
    Query(written): Query<StrMap>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Response {
    #[derive(Serialize)]
    struct Added {
        entry: Bonus,
        text: Texts,
    }
    let picked = written.get("bonusRoleToAdd").map(String::as_str);
    let roles = form_choices::roles(&visit).await.unwrap_or_default();
    let role = roles
        .into_iter()
        .find(|role| Some(role.id.as_str()) == picked);
    let Some(role) = role else {
        return StatusCode::NO_CONTENT.into_response();
    };
    let line = Added {
        entry: Bonus {
            role_id: role.id,
            name: role.name,
            weight: FIRST_WEIGHT,
        },
        text: texts(&["giv_cfg_bonus_remove", "giv_cfg_bonus_weight"]),
    };
    render_page(request, BONUS_LINE, None, "added", &line)
}

/// `POST /giveaways/settings/save`: applies the settings and keeps them under a name,
/// with a template that goes with them when asked.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let (written, said) = match settings_in_form(&visit, &request).await {
        Ok((form, sent)) => {
            let said = if form.with_template() {
                "giv_cfg_success_save_template"
            } else {
                "giv_cfg_success_save"
            };
            (apply_and_keep(&visit, &form, &sent).await, said)
        }
        Err(failure) => (Err(failure), "giv_cfg_success_save"),
    };
    let said = text(said);
    answer(&engine, &visit, request, written, &said).await
}

/// `POST /giveaways/saved/{preset_id}/apply`: puts saved settings back. Those in place
/// leave under the name `backup` first, unless saved settings already say them.
pub async fn apply_saved(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = request
        .get_path("preset_id")
        .unwrap_or_default()
        .to_string();
    let mut has_backup = false;
    let written = match settings_in_form(&visit, &request).await {
        Ok((form, sent)) => {
            has_backup = !form.backup().is_empty();
            put_back(&visit, &id, form.backup(), &sent).await
        }
        Err(failure) => Err(failure),
    };
    let said = match &written {
        Ok(name) => text_with("giv_cfg_preset_success_apply", &[("name", name)]),
        Err(_) => String::new(),
    };
    let written = written.map(|_| match has_backup {
        true => vec![PRESET_ADDED, SETTINGS_SAVED],
        false => vec![SETTINGS_SAVED],
    });
    answer(&engine, &visit, request, written, &said).await
}

/// `POST /giveaways/saved/{preset_id}/rename`: the template that goes with them follows.
pub async fn rename_saved(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = request
        .get_path("preset_id")
        .unwrap_or_default()
        .to_string();
    let form = request.form::<ContestSettings>(ContestSettings::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(_) => {
            let sent = request.prisme.checked_data();
            let name = sent.and_then(|sent| sent.get(&renamed_field(&id)));
            let name = name.map(|name| name.trim()).unwrap_or_default();
            let renamed = change_saved(&visit, &id, json!({ "name": name })).await;
            let mut done = vec![PRESET_CHANGED];
            if renamed.is_ok() && rename_twin(&visit, &id, name).await {
                done.push(TEMPLATE_CHANGED);
            }
            renamed.map(|_| done)
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let said = text("giv_cfg_preset_success_rename");
    answer(&engine, &visit, request, written, &said).await
}

/// `POST /giveaways/saved/{preset_id}/remove`
pub async fn remove_saved(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("preset_id").unwrap_or_default();
    let written = read_answer_or_why::<Value>(async {
        let named = path_with("preset_id", id)?;
        saved_settings::remove(visit.engine(), Own(visit.member.clone()), named).await
    })
    .await
    .map(|_| Vec::new())
    .map_err(refused_by);
    let said = text("giv_cfg_preset_success_delete");
    answer(&engine, &visit, request, written, &said).await
}

async fn window_in(request: &Page) -> Result<ContestWindow, Failure> {
    let form = request.form::<ContestWindow>(ContestWindow::NAME);
    match ValidationForm::try_form(form, request).await {
        Ok(form) => Ok(form.into_form()),
        Err(form) => Err(why_refused(form.forms())),
    }
}

/// How many minutes the contest lasts, however its end is written; 0 for a date that
/// can't be read.
async fn lasts(engine: &AEngine, visit: &Visit, window: &ContestWindow) -> Result<i64, DbErr> {
    let ends = match window.ending() {
        Ending::After(minutes) => return Ok(minutes),
        Ending::At(None) => return Ok(0),
        Ending::At(Some(at)) => at,
    };
    let zone: Tz = visit.timezone(engine).await?;
    let now = Utc::now();
    let clock = Clock { zone, now };
    let left = (clock.instant(ends) - now).num_milliseconds();
    // Rounded up: the field has no seconds, and "ends at 8 pm" must not close at 7:59.
    Ok((left + 59_999).div_euclid(60_000))
}

async fn read_settings(visit: &Visit) -> Option<SavedSettings> {
    read_answer(settings::read(visit.engine(), visit.member.clone())).await
}

/// The look the bot has without settings; until it says it, the settings in place.
async fn look_of_the_bot(visit: &Visit) -> Value {
    match read_settings(visit).await {
        Some(saved) if saved.defaults.is_object() => saved.defaults,
        Some(saved) => settings_in(&saved),
        None => Value::Null,
    }
}

async fn keep_template(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    changed: Option<&str>,
) -> Result<Result<Value, Failure>, Failure> {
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
) -> Result<Value, Failure> {
    let member = || Own(visit.member.clone());
    let sent = JsonBody(template);
    let written = match changed {
        Some(id) => {
            read_answer_or_why::<Value>(async {
                let named = path_with("template_id", id)?;
                templates::change(visit.engine(), member(), named, sent).await
            })
            .await
        }
        None => read_answer_or_why::<Value>(templates::add(visit.engine(), member(), sent)).await,
    };
    written.map_err(refused_by)
}

async fn all_templates(visit: &Visit) -> Vec<Value> {
    let read = templates::read(visit.engine(), visit.member.clone());
    let answer = read_answer::<Templates>(read).await;
    answer.map_or_else(Vec::new, |answer| answer.templates)
}

async fn all_saved(visit: &Visit) -> Vec<Value> {
    let read = saved_settings::read(visit.engine(), visit.member.clone());
    let answer = read_answer::<Presets>(read).await;
    answer.map_or_else(Vec::new, |answer| answer.presets)
}

/// The form, and the settings it gives: what it doesn't hold stays as saved.
async fn settings_in_form(
    visit: &Visit,
    request: &Page,
) -> Result<(ContestSettings, Value), Failure> {
    let form = request.form::<ContestSettings>(ContestSettings::NAME);
    let form = match ValidationForm::try_form(form, request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Err(why_refused(form.forms())),
    };
    let sent = request.prisme.checked_data().cloned().unwrap_or_default();
    let saved = read_settings(visit).await;
    let saved = saved.as_ref().map(settings_in).unwrap_or_default();
    let settings = form.over(&saved, &sent);
    Ok((form, settings))
}

/// What was written, as the notifications say it.
async fn apply_and_keep(
    visit: &Visit,
    form: &ContestSettings,
    sent: &Value,
) -> Result<Vec<&'static str>, Failure> {
    let presets = all_saved(visit).await;
    let over = form.over_preset();
    let name = match form.name() {
        "" => free_name("giv_cfg_preset_default", &presets),
        name => name.to_string(),
    };
    // Checked before anything is written: refused afterwards, it would leave the
    // settings applied without the saved ones promised.
    let is_taken = presets
        .iter()
        .any(|preset| preset["id"].as_str() != over && has_name(preset, &name));
    if is_taken {
        return Err(not_saved("giv_cfg_preset_error_name"));
    }
    let applied = apply(visit, sent).await?;
    // What the bot really wrote is kept, not what the form held: a text brought back
    // to the usual one isn't a choice of the server.
    let kept = json!({ "name": name, "settings": applied.config });
    let kept = match over {
        Some(id) => change_saved(visit, id, kept).await?,
        None => add_saved(visit, kept).await?,
    };
    let mut done = vec![SETTINGS_SAVED];
    done.push(if over.is_some() {
        PRESET_CHANGED
    } else {
        PRESET_ADDED
    });
    if form.with_template() {
        done.push(keep_twin(visit, &kept["preset"], &settings_in(&applied)).await?);
    }
    Ok(done)
}

/// The name of the settings put back.
async fn put_back(visit: &Visit, id: &str, backup: &str, sent: &Value) -> Result<String, Failure> {
    let presets = all_saved(visit).await;
    let preset = presets.iter().find(|preset| preset["id"] == id);
    let preset = preset.ok_or_else(|| not_saved("giv_cfg_error_save"))?;
    if !backup.is_empty() {
        // What the page shows, and not what the server holds: a change typed without
        // saving is also about to be lost.
        add_saved(visit, json!({ "name": backup, "settings": sent })).await?;
    }
    // Only theirs leave: the bot writes the keys it gets.
    apply(visit, &preset["settings"]).await?;
    Ok(preset["name"].as_str().unwrap_or_default().to_string())
}

/// `PUT /giveaways/config`, by the bot.
async fn apply(visit: &Visit, sent: &Value) -> Result<SavedSettings, Failure> {
    let path = format!("{PATH}/config");
    let mut applied = ask_bot(visit, Method::PUT, &path, sent).await?;
    if !applied["config"].is_object() {
        return Err(not_saved("giv_cfg_error_save"));
    }
    Ok(SavedSettings {
        config: applied["config"].take(),
        defaults: applied["defaults"].take(),
        labels: Value::Null,
    })
}

async fn add_saved(visit: &Visit, sent: Value) -> Result<Value, Failure> {
    let member = Own(visit.member.clone());
    let added = saved_settings::add(visit.engine(), member, JsonBody(sent));
    read_answer_or_why(added).await.map_err(refused_by)
}

async fn change_saved(visit: &Visit, id: &str, sent: Value) -> Result<Value, Failure> {
    read_answer_or_why(async {
        let named = path_with("preset_id", id)?;
        let member = Own(visit.member.clone());
        saved_settings::change(visit.engine(), member, named, JsonBody(sent)).await
    })
    .await
    .map_err(refused_by)
}

/// The template that goes with saved settings. It keeps the look just written and
/// nothing else: prize, duration and winners stay to set. The one already there is
/// rewritten and not doubled. Says which was done.
async fn keep_twin(
    visit: &Visit,
    preset: &Value,
    settings: &Value,
) -> Result<&'static str, Failure> {
    let templates = all_templates(visit).await;
    let name = preset["name"].as_str().unwrap_or_default();
    // A template of that name no saved settings point to yet is taken over: saving
    // would fail on a name already taken. The twin of other saved settings stays theirs.
    let existing = twin_of(&templates, preset["id"].as_str()).or_else(|| {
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
async fn rename_twin(visit: &Visit, preset_id: &str, name: &str) -> bool {
    let templates = all_templates(visit).await;
    let Some(twin) = twin_of(&templates, Some(preset_id)) else {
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

fn twin_of<'a>(templates: &'a [Value], preset_id: Option<&str>) -> Option<&'a Value> {
    let preset_id = preset_id?;
    templates
        .iter()
        .find(|template| template["presetId"].as_str() == Some(preset_id))
}

fn has_name(saved: &Value, name: &str) -> bool {
    let saved = saved["name"].as_str().unwrap_or_default();
    saved.trim().to_lowercase() == name.trim().to_lowercase()
}

/// The first name of the text `key` none of `saved` has yet.
fn free_name(key: &str, saved: &[Value]) -> String {
    let mut number = 1;
    loop {
        let name = text_with(key, &[("n", &number.to_string())]);
        if !saved.iter().any(|saved| has_name(saved, &name)) {
            return name;
        }
        number += 1;
    }
}

fn not_saved(key: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &text(key))
}

/// The tab the form was sent from, which says `said` where its forms speak, and each of
/// `written` in a notification; or why it was refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Vec<&str>, Failure>,
    said: &str,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    let written = match written {
        Ok(written) => written,
        Err(failure) => return Ok(refused(&request, failure, &opened.address()).await),
    };
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, said).await);
    }
    let page = show(engine, visit, request, &opened.tab).await?;
    let notifications: Vec<_> = written.into_iter().map(text).collect();
    Ok(telling_in_page(page, said, &notifications))
}
