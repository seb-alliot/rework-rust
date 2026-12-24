//! What the forms and the buttons of the page write. The bot keeps what it changes
//! on Discord, and checks it; the rest is written here.
use runique::{
    axum::{extract::rejection::QueryRejection, http::Method},
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::{
    Asked, PATH, Tab, answer, counters,
    rows::{self, rows_in, unread},
    said_by_the_bot, show, thread_drafts as unsaved_threads,
};
use super::{auto_threads as rules_page, thread_panels as panels_page};
use crate::common::{format::is_discord_id, request::JsonBody, response::Failure};
use crate::formulaires::channels_management::{
    AccessToTempChannels, ChannelFeature, PinnedMessage, RenamedChannel, RenamedOpenChannel,
    ReservedOpenChannel, SentSettings, TrapChannel,
};
use crate::guild::{
    access::Own,
    channels::{
        auto_threads::{self, Doing, enter},
        thread_drafts::{self, Making, is_draft},
        thread_panels, thread_rows,
    },
    journal,
};
use crate::pages::dashboard::shared::{
    htmx_forms::{
        check_action, is_from_htmx, moved_to, refused, saved, saying, saying_failed,
        saying_for_information, why_refused,
    },
    member_visit::{OwnVisit, Visit},
    route_answers::{path_with, read_long_answer_or_say},
    translated_texts::{text, text_with},
};

type Settings = Map<String, Value>;
type Queried = Result<Query<Asked>, QueryRejection>;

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
            let form = sent::<PinnedMessage>(&request, PinnedMessage::NAME).await;
            form.map(|form| form.body())
        }
        Tab::AccessRequests => {
            let form = sent::<AccessToTempChannels>(&request, AccessToTempChannels::NAME).await;
            form.map(|form| form.body())
        }
        Tab::Honeypot => {
            let form = sent::<TrapChannel>(&request, TrapChannel::NAME).await;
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
            return saying(part, &text("cm_honeypot_created"));
        }
        saved(part)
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
        saved(part)
    } else {
        saying_failed(part, &text("cm_sticky_saved_not_posted"))
    }
}

/// `POST /channels-management/by-channel/{channel_id}/{change}`: `feature`,
/// `rename` or `delete`.
pub async fn change_channel(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let (id, change) = (in_path(&request, "channel_id"), in_path(&request, "change"));
    let doing = if change == "delete" {
        Doing::Removing
    } else {
        Doing::Writing
    };
    enter(&engine.db, &visit.member, doing).await?;
    if !is_discord_id(&id) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let path = format!("{PATH}/channel/{id}");
    let done = match change.as_str() {
        "feature" => turn_feature(&engine, &visit, &request, &id).await,
        "rename" => {
            let form = request.form::<RenamedChannel>(RenamedChannel::NAME);
            match ValidationForm::try_form(form, &request).await {
                Ok(form) => {
                    let name = form.cleaned::<String>("name").unwrap_or_default();
                    let sent = ask(&visit, Method::PATCH, &path, json!({ "name": name })).await;
                    sent.map(|_| ())
                }
                Err(form) => Err(why_refused(form.forms())),
            }
        }
        "delete" => {
            check_action(&request).await?;
            let sent = ask(&visit, Method::DELETE, &path, json!({})).await;
            sent.map(|_| ())
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let asked = Asked {
        channel: Some(id).filter(|_| change != "delete"),
        ..Asked::default()
    };
    if let Err(failure) = done {
        let back = asked.address(visit.guild_id(), Tab::ByChannel);
        return Ok(refused(&request, failure, &back).await);
    }
    finish(&engine, &visit, request, Tab::ByChannel, &asked, |part| {
        part
    })
    .await
}

async fn turn_feature(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    channel_id: &str,
) -> Result<(), Failure> {
    let form = request.form::<ChannelFeature>(ChannelFeature::NAME);
    let form = match ValidationForm::try_form(form, request).await {
        Ok(form) => form,
        Err(form) => return Err(why_refused(form.forms())),
    };
    let name = form.turn(engine, visit.guild_id(), channel_id).await?;
    let (action, state) = if form.is_on() {
        ("Activation", "activé")
    } else {
        ("Désactivation", "désactivé")
    };
    let entry = journal::Entry {
        module: "Salons",
        action: &format!("{action} : {name}"),
        details: &format!("Salon {channel_id} · {name} {state}"),
        kind: "Settings",
        channel_id: Some(channel_id),
    };
    journal::note(&engine.db, &visit.member, entry).await;
    Ok(())
}

/// `POST /channels-management/sticky/{channel_id}/{change}`: `repost` or `delete`.
pub async fn change_pinned(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let (id, change) = (in_path(&request, "channel_id"), in_path(&request, "change"));
    let doing = if change == "delete" {
        Doing::Removing
    } else {
        Doing::Writing
    };
    enter(&engine.db, &visit.member, doing).await?;
    check_action(&request).await?;
    let path = format!("{PATH}/sticky/{}", urlencoding::encode(&id));
    let (method, path) = match change.as_str() {
        "repost" => (Method::POST, format!("{path}/repost")),
        "delete" => (Method::DELETE, path),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let asked = Asked::default();
    if let Err(failure) = ask(&visit, method, &path, json!({})).await {
        let back = asked.address(visit.guild_id(), Tab::Pinned);
        return Ok(refused(&request, failure, &back).await);
    }
    // Nothing of the page changes: what is being written stays.
    if change == "repost" {
        return Ok(only_saying(
            &request,
            &visit,
            Tab::Pinned,
            "cm_sticky_reposted",
        ));
    }
    finish(&engine, &visit, request, Tab::Pinned, &asked, |part| part).await
}

/// `POST /channels-management/stats/scan`: has the bot read the old messages.
/// `force` starts over.
pub async fn scan_history(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    check_action(&request).await?;
    let sent = request.prisme.checked_data();
    let starts_over = sent.is_some_and(|sent| sent.contains_key("force"));
    let path = format!("{PATH}/rescan-stats");
    let body = json!({ "force": starts_over });
    if let Err(failure) = ask(&visit, Method::POST, &path, body).await {
        let back = Asked::default().address(visit.guild_id(), Tab::Counters);
        return Ok(refused(&request, failure, &back).await);
    }
    Ok(only_saying(
        &request,
        &visit,
        Tab::Counters,
        "cm_scan_launched",
    ))
}

/// `POST /channels-management/temp-voice/{channel_id}/{change}`: `rename`,
/// `reserve` or `close` a voice channel a member opened.
pub async fn change_open_channel(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    let asked = Asked {
        sub: Some("active".to_string()),
        ..Asked::default()
    };
    let back = asked.address(visit.guild_id(), Tab::TempVoice);
    let body = match in_path(&request, "change").as_str() {
        "rename" => {
            let form = request.form::<RenamedOpenChannel>(RenamedOpenChannel::NAME);
            match ValidationForm::try_form(form, &request).await {
                Ok(form) => {
                    json!({ "name": form.cleaned::<String>("name").unwrap_or_default() })
                }
                Err(form) => {
                    let failure = why_refused(form.forms());
                    return Ok(refused(&request, failure, &back).await);
                }
            }
        }
        "reserve" => {
            let form = request.form::<ReservedOpenChannel>(ReservedOpenChannel::NAME);
            match ValidationForm::try_form(form, &request).await {
                Ok(form) => json!({ "roleId": form.role_id() }),
                Err(form) => {
                    let failure = why_refused(form.forms());
                    return Ok(refused(&request, failure, &back).await);
                }
            }
        }
        "close" => {
            check_action(&request).await?;
            json!({ "action": "DELETE" })
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let id = in_path(&request, "channel_id");
    let path = format!("{PATH}/temp-voice/channels/{}", urlencoding::encode(&id));
    if let Err(failure) = ask(&visit, Method::PATCH, &path, body).await {
        return Ok(refused(&request, failure, &back).await);
    }
    finish(&engine, &visit, request, Tab::TempVoice, &asked, |part| {
        part
    })
    .await
}

/// Whether `settings` are those `saved` has.
fn are_those_of(settings: &Settings, saved: &Value) -> bool {
    let mut settings = settings.iter();
    settings.all(|(name, value)| saved[name.as_str()] == *value)
}

/// Has the bot save `settings` in the configuration `id`, with its rows as they are
/// kept: it checks all of it and writes the journal, once. Nothing is done when nothing
/// changed since it was last saved.
async fn save_config(
    engine: &AEngine,
    visit: &Visit,
    id: &str,
    mut settings: Settings,
) -> Result<Value, Failure> {
    let guild_id = visit.guild_id();
    let _turn = thread_rows::turn(guild_id, id).await;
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
    thread_rows::settle(engine, guild_id, id).await;
    Ok(answer)
}

/// The same for the panel `id`, whose message the bot then writes again. The new
/// buttons, still drafts, come with it.
async fn save_buttons_and_panel(
    engine: &AEngine,
    visit: &Visit,
    id: &str,
    mut settings: Settings,
) -> Result<Value, Failure> {
    let guild_id = visit.guild_id();
    let _turn = thread_rows::turn(guild_id, id).await;
    let panel = rows::saved_panel(visit, id).await?;
    let buttons = rows_in(&panel["buttons"]);
    let added = thread_drafts::new_buttons_of(engine, &visit.member, id).await?;
    if added.is_empty()
        && are_those_of(&settings, &panel)
        && !thread_rows::have_changed(engine, guild_id, id, &buttons).await?
    {
        return Ok(Value::Null);
    }
    let buttons = rows::with_new_ones(buttons, &added);
    settings.insert("buttons".to_string(), buttons.into());
    let path = format!("/auto-thread/panels/{}", urlencoding::encode(id));
    let answer = ask(visit, Method::PUT, &path, Value::Object(settings)).await?;
    thread_rows::settle(engine, guild_id, id).await;
    for button in added {
        forget_saved(engine, visit, Making::Button, &button.id).await;
    }
    Ok(answer)
}

/// `POST /channels-management/auto-thread/rules`: the rules `?config=` names. Those of
/// a draft are written with all of its rows, then the draft is dropped.
pub async fn save_rules(
    Extension(engine): Extension<AEngine>,
    asked: Queried,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    let Query(mut asked) = asked.unwrap_or_default();
    let id = asked.config.clone().unwrap_or_default();
    let is_new = is_draft(&id);
    let sent = match sent_settings(&request).await {
        Ok(mut settings) if is_new => {
            match thread_drafts::opened(&engine, &visit.member, Making::Rules, &id).await {
                Ok(draft) => {
                    let rules = unsaved_threads::rules_to_save(draft);
                    settings.insert("namingRules".to_string(), rules);
                    let settings = Value::Object(settings);
                    ask(&visit, Method::POST, "/auto-thread/configs", settings).await
                }
                Err(failure) => Err(failure),
            }
        }
        Ok(settings) => save_config(&engine, &visit, &id, settings).await,
        Err(failure) => Err(failure),
    };
    let answer = match sent {
        Ok(answer) => answer,
        Err(failure) => return Ok(back_to_threads(&visit, &request, &asked, failure).await),
    };
    if is_new {
        forget_saved(&engine, &visit, Making::Rules, &id).await;
        asked.config = id_in(&answer, "config");
        asked.channel = None;
    }
    show_threads(&engine, &visit, request, &asked, is_new, saved).await
}

/// `POST /channels-management/auto-thread/rules/{config_id}/{change}`: `up`, `down`,
/// `duplicate` or `delete`, or `keep` for the rules that name its threads, all at once;
/// for one that isn't saved, `start`, `keep` or `delete`.
pub async fn change_rules(
    Extension(engine): Extension<AEngine>,
    asked: Queried,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(mut asked) = asked.unwrap_or_default();
    let (id, change) = (in_path(&request, "config_id"), in_path(&request, "change"));
    if unsaved_threads::is_unsaved(&id) {
        let (making, what) = (Making::Rules, (id.as_str(), change.as_str()));
        return unsaved_threads::change(&engine, &visit, request, asked, making, what).await;
    }
    if change == "keep" {
        enter(&engine.db, &visit.member, Doing::Writing).await?;
        if let Err(failure) = replace_rules(&engine, &visit, &request, &id).await {
            return Ok(back_to_threads(&visit, &request, &asked, failure).await);
        }
        return show_threads(&engine, &visit, request, &asked, false, |part| part).await;
    }
    // Each route checks the right it needs.
    enter(&engine.db, &visit.member, Doing::Reading).await?;
    check_action(&request).await?;
    let own = || Own(visit.member.clone());
    let done = match change.as_str() {
        "up" | "down" => match rules_page::moved(&visit, &id, change == "up").await {
            Some(order) => {
                let reorder = auto_threads::reorder(visit.engine(), own(), JsonBody(order));
                read_long_answer_or_say::<Value>(reorder).await
            }
            // Someone moved them meanwhile: the list as it is says it.
            None => Ok(Value::Null),
        },
        "duplicate" => {
            let copy = auto_threads::duplicate(visit.engine(), own(), path_with("id", &id)?);
            read_long_answer_or_say::<Value>(copy).await
        }
        "delete" => {
            let removal = auto_threads::remove(visit.engine(), own(), path_with("id", &id)?);
            read_long_answer_or_say::<Value>(removal).await
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let answer = match done {
        Ok(answer) => answer,
        Err(why) => {
            let failure = Failure::refused(StatusCode::BAD_REQUEST, &why);
            return Ok(back_to_threads(&visit, &request, &asked, failure).await);
        }
    };
    match change.as_str() {
        "duplicate" => asked.config = id_in(&answer, "config"),
        "delete" => asked.config = None,
        _ => {}
    }
    let shows_others = matches!(change.as_str(), "duplicate" | "delete");
    show_threads(&engine, &visit, request, &asked, shows_others, |part| part).await
}

/// Those of a text that is imported, or those a new way to name the threads starts
/// with, in the place of the ones the configuration `id` has. Their form checks the
/// token.
async fn replace_rules(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    id: &str,
) -> Result<(), Failure> {
    let mut settings = sent_settings(request).await?;
    let Some(Value::Array(rules)) = settings.remove("namingRules") else {
        let why = text("api_err_tv_payload_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    rows::put_all_rules(engine, visit, id, rules).await
}

/// `POST /channels-management/auto-thread/panels`: the panel `?panel=` names. A draft
/// is written with all of its buttons, then dropped.
pub async fn save_panel(
    Extension(engine): Extension<AEngine>,
    asked: Queried,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    let Query(mut asked) = asked.unwrap_or_default();
    let id = asked.panel.clone().unwrap_or_default();
    let is_new = is_draft(&id);
    let sent = match sent_settings(&request).await {
        Ok(mut settings) if is_new => {
            match thread_drafts::opened(&engine, &visit.member, Making::Panel, &id).await {
                Ok(draft) => {
                    settings.insert("buttons".to_string(), draft.rows.into());
                    let own = Own(visit.member.clone());
                    let panel = JsonBody(Value::Object(settings));
                    let added = thread_panels::add(visit.engine(), own, panel);
                    read_long_answer_or_say::<Value>(added)
                        .await
                        .map_err(|why| Failure::refused(StatusCode::BAD_REQUEST, &why))
                }
                Err(failure) => Err(failure),
            }
        }
        Ok(settings) => save_buttons_and_panel(&engine, &visit, &id, settings).await,
        Err(failure) => Err(failure),
    };
    let answer = match sent {
        Ok(answer) => answer,
        Err(failure) => return Ok(back_to_threads(&visit, &request, &asked, failure).await),
    };
    if is_new {
        forget_saved(&engine, &visit, Making::Panel, &id).await;
        asked.panel = id_in(&answer, "panel");
        asked.channel = None;
    }
    // Saved, but its message on Discord couldn't be changed.
    let unpublished = answer["publishError"].as_str().unwrap_or_default();
    show_threads(&engine, &visit, request, &asked, is_new, |part| {
        if unpublished.is_empty() {
            saved(part)
        } else {
            saying_failed(part, unpublished)
        }
    })
    .await
}

/// `POST /channels-management/auto-thread/panels/{panel_id}/{change}`: `publish` or
/// `delete`; for one that isn't saved, `start`, `keep` or `delete`.
pub async fn change_panel(
    Extension(engine): Extension<AEngine>,
    asked: Queried,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(mut asked) = asked.unwrap_or_default();
    let (id, change) = (in_path(&request, "panel_id"), in_path(&request, "change"));
    if unsaved_threads::is_unsaved(&id) {
        let (making, what) = (Making::Panel, (id.as_str(), change.as_str()));
        return unsaved_threads::change(&engine, &visit, request, asked, making, what).await;
    }
    let doing = if change == "delete" {
        Doing::Removing
    } else {
        Doing::Writing
    };
    enter(&engine.db, &visit.member, doing).await?;
    check_action(&request).await?;
    let path = format!("/auto-thread/panels/{}", urlencoding::encode(&id));
    let (method, path) = match change.as_str() {
        "publish" => (Method::POST, format!("{path}/publish")),
        "delete" => (Method::DELETE, path),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    if let Err(failure) = ask(&visit, method, &path, json!({})).await {
        return Ok(back_to_threads(&visit, &request, &asked, failure).await);
    }
    if change == "delete" {
        thread_rows::settle(&engine, visit.guild_id(), &id).await;
        asked.panel = None;
        return show_threads(&engine, &visit, request, &asked, true, |part| part).await;
    }
    let published = panels_page::published(&visit, &id).await;
    show_threads(&engine, &visit, request, &asked, false, |part| {
        saying(part, &published)
    })
    .await
}

pub(super) fn in_path(request: &Page, name: &str) -> String {
    request.get_path(name).unwrap_or_default().to_string()
}

/// Drops the draft that was just saved. It is saved all the same when that fails: the
/// draft goes by itself within the hour.
async fn forget_saved(engine: &AEngine, visit: &Visit, making: Making, id: &str) {
    if thread_drafts::forget(engine, &visit.member, making, id)
        .await
        .is_err()
    {
        tracing::warn!(id, "brouillon enregistré, mais pas effacé");
    }
}

/// The id of what was just made, as the answer gives it.
fn id_in(answer: &Value, made: &str) -> Option<String> {
    answer[made]["id"].as_str().map(str::to_string)
}

/// The form `name`, once accepted.
async fn sent<T: RuniqueForm>(request: &Page, name: &'static str) -> Result<T, Failure> {
    let sent = sent_or_why(request, name).await;
    sent.map_err(|(_, failure)| failure)
}

/// The same; refused, it comes with why.
pub(super) async fn sent_or_why<T: RuniqueForm>(
    request: &Page,
    name: &'static str,
) -> Result<T, (T, Failure)> {
    match ValidationForm::try_form(request.form::<T>(name), request).await {
        Ok(form) => Ok(form.into_form()),
        Err(form) => {
            let failure = why_refused(form.forms());
            Err((form, failure))
        }
    }
}

/// The settings of a tab: those whose name starts as its own do. It changes no other.
async fn own_settings(request: &Page, start: &str) -> Result<Value, Failure> {
    let mut settings = sent_settings(request).await?;
    settings.retain(|name, _| name.starts_with(start));
    Ok(Value::Object(settings))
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

pub(super) async fn sent_settings(request: &Page) -> Result<Settings, Failure> {
    let form = sent::<SentSettings>(request, SentSettings::NAME).await?;
    Ok(form.settings())
}

/// Has the bot do it.
pub(super) async fn ask(
    visit: &Visit,
    method: Method,
    path: &str,
    body: Value,
) -> Result<Value, Failure> {
    let answer = visit.send_to_bot(method, path, &body).await;
    answer.map_err(|refusal| Failure::refused(refusal.status, &said_by_the_bot::why(refusal)))
}

/// `name`, a text, without drawing anything again.
fn only_saying(request: &Page, visit: &Visit, tab: Tab, name: &str) -> Response {
    if is_from_htmx(&request.headers) {
        return saying(StatusCode::NO_CONTENT.into_response(), &text(name));
    }
    Redirect::to(&Asked::default().address(visit.guild_id(), tab)).into_response()
}

pub(super) async fn back_to_threads(
    visit: &Visit,
    request: &Page,
    asked: &Asked,
    failure: Failure,
) -> Response {
    let back = asked.address(visit.guild_id(), Tab::AutoThread);
    refused(request, failure, &back).await
}

/// The tab of the threads, at another address when it `shows_others`.
pub(super) async fn show_threads(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
    shows_others: bool,
    tell: impl FnOnce(Response) -> Response,
) -> Result<Response, Failure> {
    let address = asked.address(visit.guild_id(), Tab::AutoThread);
    finish(engine, visit, request, Tab::AutoThread, asked, |part| {
        tell(if shows_others {
            moved_to(part, &address)
        } else {
            part
        })
    })
    .await
}

/// `tab` as it is then. `tell` adds what the page says.
pub(super) async fn finish(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: Tab,
    asked: &Asked,
    tell: impl FnOnce(Response) -> Response,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        let address = asked.address(visit.guild_id(), tab);
        return Ok(Redirect::to(&address).into_response());
    }
    Ok(tell(show(engine, visit, request, tab, asked).await?))
}
