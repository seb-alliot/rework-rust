//! The rules that name the channels, and the panels that open a thread.
use runique::{
    axum::http::Method,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    Queried, ask, back_to_threads,
    configurations::{save_buttons_and_panel, save_config},
    forget_saved, id_in, in_path, sent_settings, show_threads,
};
use crate::{
    rows,
    threads::{
        auto_threads as rules_page, thread_drafts as unsaved_threads, thread_panels as panels_page,
    },
};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::visit::member_visit::{OwnVisit, Visit};
use guild_channels::threads::{
    auto_threads::{self, Doing, enter},
    thread_drafts::{self, Making, is_draft},
    thread_panels, thread_rows,
};
use guild_core::access::Own;
use tools::{
    answers::route_answers::{path_with, read_long_answer_or_say},
    forms::htmx_forms::{check_action, saved_form, saying_failed, with_failure_message},
    writing::translated_texts::text,
};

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
            match thread_drafts::open_draft(&engine, &visit.member, Making::Rules, &id).await {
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
    show_threads(&engine, &visit, request, &asked, is_new, saved_form).await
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
        return Box::pin(unsaved_threads::change(
            &engine, &visit, request, asked, making, what,
        ))
        .await;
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
            match thread_drafts::open_draft(&engine, &visit.member, Making::Panel, &id).await {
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
            saved_form(part)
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
        return Box::pin(unsaved_threads::change(
            &engine, &visit, request, asked, making, what,
        ))
        .await;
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
        thread_rows::settle_parent(&engine, visit.guild_id(), &id).await;
        asked.panel = None;
        return show_threads(&engine, &visit, request, &asked, true, |part| part).await;
    }
    let published = panels_page::published(&visit, &id).await;
    show_threads(&engine, &visit, request, &asked, false, |part| {
        with_failure_message(part, &published)
    })
    .await
}
