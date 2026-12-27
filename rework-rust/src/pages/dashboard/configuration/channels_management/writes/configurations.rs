//! The settings of a tab.
use runique::{
    axum::http::Method,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    Queried, Settings, ask, features::are_those_of, finish, forget_saved, own_settings, sent_form,
};
use crate::{
    PATH, Tab, answer,
    rows::{self, rows_in, unread},
    said_by_the_bot,
    voice::counters,
};
use base_web::response::Failure;
use dashboard_frame::visit::{
    member_visit::{OwnVisit, Visit},
    server_clock::clock_of,
};
use forms_channels_management::{AccessToTempChannels, PinnedMessage, TrapChannel};
use guild_channels::threads::{
    auto_threads::{Doing, enter},
    thread_drafts::{self, Making},
    thread_rows,
};
use tools::{
    forms::htmx_forms::{
        refused, saved_form, saying_failed, saying_for_information, with_failure_message,
    },
    writing::translated_texts::{text, text_with},
};

/// `POST /channels-management/{tab}`: the settings of a tab.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    asked: Queried,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    let Query(asked) = asked.unwrap_or_default();
    let Some(tab) = Tab::named(request.get_path("tab")) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let sent = match tab {
        Tab::Pinned => {
            let form = sent_form::<PinnedMessage>(&request, PinnedMessage::NAME).await;
            let clock = clock_of(&engine, &visit).await?;
            form.map(|form| form.body(|zone, at| clock.elsewhere(Some(zone)).instant(at)))
        }
        Tab::AccessRequests => {
            let form =
                sent_form::<AccessToTempChannels>(&request, AccessToTempChannels::NAME).await;
            form.map(|form| form.body())
        }
        Tab::Honeypot => {
            let form = sent_form::<TrapChannel>(&request, TrapChannel::NAME).await;
            form.map(|form| form.body())
        }
        Tab::Counters => match own_settings(&request, "stats").await {
            Ok(settings) => with_own_counters(&visit, settings).await,
            Err(failure) => Err(failure),
        },
        Tab::TempVoice => match own_settings(&request, "tempVoice").await {
            Ok(settings) => with_generators(&visit, settings).await,
            Err(failure) => Err(failure),
        },
        Tab::ByChannel | Tab::AutoThread => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let back = asked.address(visit.guild_id(), tab);
    let body = match sent {
        Ok(body) => body,
        Err(failure) => return Ok(refused(&request, failure, &back).await),
    };
    let makes_trap = body.get("createHoneypotChannel").is_some();
    let (method, path) = if tab == Tab::Pinned {
        (Method::POST, format!("{PATH}/sticky"))
    } else {
        (Method::PATCH, PATH.to_string())
    };
    let answer = match ask(&visit, method, &path, body).await {
        Ok(answer) => answer,
        Err(failure) => return Ok(refused(&request, failure, &back).await),
    };
    finish(&engine, &visit, request, tab, &asked, |part| {
        if tab == Tab::Pinned {
            return say_whether_posted(part, &answer);
        }
        if let Some(notices) = said_by_the_bot::notices(&answer) {
            return saying_for_information(part, &notices);
        }
        if makes_trap && answer["resolved"]["honeypotChannelId"].is_string() {
            return with_failure_message(part, &text("cm_honeypot_created"));
        }
        saved_form(part)
    })
    .await
}

/// A pinned message is saved even when Discord doesn't take it.
fn say_whether_posted(part: Response, answer: &Value) -> Response {
    let rejection = answer["rejection"].as_str().unwrap_or_default();
    if !rejection.is_empty() {
        let why = text_with("api_err_tv_sticky_json_invalid", &[("detail", rejection)]);
        return saying_failed(part, &why);
    }
    if answer["posted"].as_bool() == Some(true) {
        saved_form(part)
    } else {
        saying_failed(part, &text("cm_sticky_saved_not_posted"))
    }
}

/// Has the bot save `settings` in the configuration `id`, with its rows as they are
/// kept: it checks all of it and writes the journal, once. Nothing is done when nothing
/// changed since it was last saved.
pub(super) async fn save_config(
    engine: &AEngine,
    visit: &Visit,
    id: &str,
    mut settings: Settings,
) -> Result<Value, Failure> {
    let guild_id = visit.guild_id();
    let _turn = thread_rows::wait_for_turn(guild_id, id).await;
    let config = rows::config(visit, id).await?;
    let rules = rows_in(&config["namingRules"]);
    if are_those_of(&settings, &config)
        && !thread_rows::have_changed(engine, guild_id, id, &rules).await?
    {
        return Ok(Value::Null);
    }
    settings.insert("namingRules".to_string(), rules.into());
    let path = format!("/auto-thread/configs/{}", urlencoding::encode(id));
    let answer = ask(visit, Method::PUT, &path, Value::Object(settings)).await?;
    thread_rows::settle_parent(engine, guild_id, id).await;
    Ok(answer)
}

/// The same for the panel `id`, whose message the bot then writes again. The new
/// buttons, still drafts, come with it.
pub(super) async fn save_buttons_and_panel(
    engine: &AEngine,
    visit: &Visit,
    id: &str,
    mut settings: Settings,
) -> Result<Value, Failure> {
    let guild_id = visit.guild_id();
    let _turn = thread_rows::wait_for_turn(guild_id, id).await;
    let panel = rows::saved_panel(visit, id).await?;
    let buttons = rows_in(&panel["buttons"]);
    let added = thread_drafts::new_buttons_of(engine, &visit.member, id).await?;
    if added.is_empty()
        && are_those_of(&settings, &panel)
        && !thread_rows::have_changed(engine, guild_id, id, &buttons).await?
    {
        return Ok(Value::Null);
    }
    let buttons = rows::with_draft_buttons(buttons, &added);
    settings.insert("buttons".to_string(), buttons.into());
    let path = format!("/auto-thread/panels/{}", urlencoding::encode(id));
    let answer = ask(visit, Method::PUT, &path, Value::Object(settings)).await?;
    thread_rows::settle_parent(engine, guild_id, id).await;
    for button in added {
        forget_saved(engine, visit, Making::Button, &button.id).await;
    }
    Ok(answer)
}

/// The counters of the server's own have forms of their own (`rows/counters.rs`): the
/// bot, which replaces them all, is sent those that are saved.
async fn with_own_counters(visit: &Visit, mut settings: Value) -> Result<Value, Failure> {
    let saved = answer::ask(visit).await.ok_or_else(unread)?;
    if let Some(sent) = settings["statsConfig"].as_object_mut() {
        let own = saved.stats_config.unwrap_or_default().remove(counters::OWN);
        sent.insert(counters::OWN.to_string(), own.unwrap_or_else(|| json!([])));
    }
    Ok(settings)
}

/// The same for the generators besides the main one (`rows/generators.rs`), which go
/// with it: the bot leaves out one whose channel it now has.
async fn with_generators(visit: &Visit, mut settings: Value) -> Result<Value, Failure> {
    if settings.get("tempVoiceChannelId").is_some() {
        let saved = answer::ask(visit).await.ok_or_else(unread)?;
        settings["tempVoiceGenerators"] = saved.temp_voice_generators.into();
    }
    Ok(settings)
}
