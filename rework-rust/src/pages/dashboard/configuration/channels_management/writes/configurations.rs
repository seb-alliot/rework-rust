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
use guild_channels::{
    management::pinned::{self, Saved},
    threads::{
        auto_threads::{self, Doing, enter},
        thread_drafts::{self, Making},
        thread_panels, thread_rows,
    },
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
    if tab == Tab::Pinned {
        let saved = match pinned::save(&engine, &visit.member, &body).await {
            Ok(saved) => saved,
            Err(failure) => return Ok(refused(&request, failure, &back).await),
        };
        return finish(&engine, &visit, request, tab, &asked, |part| {
            say_whether_posted(part, &saved)
        })
        .await;
    }
    let makes_trap = body.get("createHoneypotChannel").is_some();
    let answer = match ask(&visit, Method::PATCH, PATH, body).await {
        Ok(answer) => answer,
        Err(failure) => return Ok(refused(&request, failure, &back).await),
    };
    finish(&engine, &visit, request, tab, &asked, |part| {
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
fn say_whether_posted(part: Response, saved: &Saved) -> Response {
    if !saved.rejection.is_empty() {
        let detail = [("detail", saved.rejection.as_str())];
        return saying_failed(part, &text_with("api_err_tv_sticky_json_invalid", &detail));
    }
    if saved.posted {
        saved_form(part)
    } else {
        saying_failed(part, &text("cm_sticky_saved_not_posted"))
    }
}

/// Saves `settings` in the configuration `id`, with its rows as they are kept. Nothing is
/// done, the journal included, when nothing changed since it was last saved.
pub(super) async fn save_config(
    engine: &AEngine,
    visit: &Visit,
    id: &str,
    mut settings: Settings,
) -> Result<(), Failure> {
    let guild_id = visit.guild_id();
    let _turn = thread_rows::wait_for_turn(guild_id, id).await;
    let config = rows::config(visit, id).await?;
    let rules = rows_in(&config["namingRules"]);
    if are_those_of(&settings, &config)
        && !thread_rows::have_changed(engine, guild_id, id, &rules).await?
    {
        return Ok(());
    }
    settings.insert("namingRules".to_string(), rules.into());
    let settings = Value::Object(settings);
    auto_threads::saving::replace(engine, &visit.member, id, &settings).await?;
    thread_rows::settle_parent(engine, guild_id, id).await;
    Ok(())
}

/// The same for the panel `id`, whose message is then written again. The new
/// buttons, still drafts, come with it. Tells why its message couldn't be.
pub(super) async fn save_buttons_and_panel(
    engine: &AEngine,
    visit: &Visit,
    id: &str,
    mut settings: Settings,
) -> Result<Option<String>, Failure> {
    let guild_id = visit.guild_id();
    let _turn = thread_rows::wait_for_turn(guild_id, id).await;
    let panel = rows::saved_panel(visit, id).await?;
    let buttons = rows_in(&panel["buttons"]);
    let added = thread_drafts::new_buttons_of(engine, &visit.member, id).await?;
    if added.is_empty()
        && are_those_of(&settings, &panel)
        && !thread_rows::have_changed(engine, guild_id, id, &buttons).await?
    {
        return Ok(None);
    }
    let buttons = rows::with_draft_buttons(buttons, &added);
    settings.insert("buttons".to_string(), buttons.into());
    let settings = Value::Object(settings);
    let saved = thread_panels::published::save(engine, &visit.member, id, &settings).await?;
    thread_rows::settle_parent(engine, guild_id, id).await;
    for button in added {
        forget_saved(engine, visit, Making::Button, &button.id).await;
    }
    Ok(saved.not_published)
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
