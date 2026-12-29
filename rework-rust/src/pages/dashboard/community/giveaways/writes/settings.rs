//! The settings, and the looks saved.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    serde::de::IgnoredAny,
};

use super::{
    answer, free_name, has_name, not_saved,
    templates::{TEMPLATE_CHANGED, keep_twin, rename_twin},
};
use crate::{
    known::settings_in,
    saved::{Presets, SavedSettings},
};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    community::bot_deeds::{done_by, refused_by},
    visit::member_visit::{OwnVisit, Visit},
};
use guild_core::access::Own;
use guild_giveaways::{
    formulaires::{SavedConfiguration, renamed_field},
    saved_settings, settings, settings_changes,
};
use tools::{
    answers::route_answers::{path_with, read_answer, read_answer_or_why},
    forms::htmx_forms::{check_action, why_refused},
    writing::translated_texts::{text, text_with},
};

// What the notifications say beside the page itself.
const SETTINGS_SAVED: &str = "api_ok_update_giveaway_config";

const PRESET_ADDED: &str = "api_ok_create_giveaway_config_preset";

const PRESET_CHANGED: &str = "api_ok_update_giveaway_config_preset";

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
            restore_settings(&visit, &id, form.backup(), &sent).await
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
    let form = request.form::<SavedConfiguration>(SavedConfiguration::NAME);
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
    let written = read_answer_or_why::<IgnoredAny>(async {
        let named = path_with("preset_id", id)?;
        saved_settings::remove(visit.engine(), Own(visit.member.clone()), named).await
    })
    .await
    .map(|_| Vec::new())
    .map_err(refused_by);
    let said = text("giv_cfg_preset_success_delete");
    answer(&engine, &visit, request, written, &said).await
}

async fn read_settings(visit: &Visit) -> Option<SavedSettings> {
    read_answer(settings::read(visit.engine(), visit.member.clone())).await
}

/// The look the bot has without settings; until it says it, the settings in place.
pub(super) async fn look_of_the_bot(visit: &Visit) -> Value {
    match read_settings(visit).await {
        Some(saved) if saved.defaults.is_object() => saved.defaults,
        Some(saved) => settings_in(&saved),
        None => Value::Null,
    }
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
) -> Result<(SavedConfiguration, Value), Failure> {
    let form = request.form::<SavedConfiguration>(SavedConfiguration::NAME);
    let form = match ValidationForm::try_form(form, request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Err(why_refused(form.forms())),
    };
    let nothing = StrMap::new();
    let sent = request.prisme.checked_data().unwrap_or(&nothing);
    let saved = read_settings(visit).await;
    let saved = saved.as_ref().map(settings_in).unwrap_or_default();
    let settings = form.over(&saved, sent);
    Ok((form, settings))
}

/// What was written, as the notifications say it.
async fn apply_and_keep(
    visit: &Visit,
    form: &SavedConfiguration,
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
    // What was really written is kept, not what the form held: a text brought back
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
async fn restore_settings(
    visit: &Visit,
    id: &str,
    backup: &str,
    sent: &Value,
) -> Result<String, Failure> {
    let presets = all_saved(visit).await;
    let preset = presets.iter().find(|preset| preset["id"] == id);
    let preset = preset.ok_or_else(|| not_saved("giv_cfg_error_save"))?;
    if !backup.is_empty() {
        // What the page shows, and not what the server holds: a change typed without
        // saving is also about to be lost.
        add_saved(visit, json!({ "name": backup, "settings": sent })).await?;
    }
    // Only theirs leave: what isn't sent stays.
    apply(visit, &preset["settings"]).await?;
    Ok(preset["name"].as_str().unwrap_or_default().to_string())
}

/// `PUT /giveaways/config`
async fn apply(visit: &Visit, sent: &Value) -> Result<SavedSettings, Failure> {
    let member = Own(visit.member.clone());
    let applied = settings_changes::save(visit.engine(), member, JsonBody(sent.clone()));
    let mut applied = done_by(applied).await?;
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
