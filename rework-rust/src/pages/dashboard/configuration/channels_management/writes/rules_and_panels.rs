//! The rules that name the channels, and the panels that open a thread.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{
    Queried, Settings, back_to_threads,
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
    thread_panels::{self, published},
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
                    let made = auto_threads::saving::create(&engine, &visit.member, &settings);
                    made.await.map(|config| Some(config.id))
                }
                Err(failure) => Err(failure),
            }
        }
        Ok(settings) => save_config(&engine, &visit, &id, settings)
            .await
            .map(|()| None),
        Err(failure) => Err(failure),
    };
    let made = match sent {
        Ok(made) => made,
        Err(failure) => return Ok(back_to_threads(&visit, &request, &asked, failure).await),
    };
    if is_new {
        forget_saved(&engine, &visit, Making::Rules, &id).await;
        asked.config = made;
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
    let settings = match sent_settings(&request).await {
        Ok(settings) => settings,
        Err(failure) => return Ok(back_to_threads(&visit, &request, &asked, failure).await),
    };
    let sent = if is_new {
        add_panel(&engine, &visit, &id, settings).await
    } else {
        let saved = save_buttons_and_panel(&engine, &visit, &id, settings).await;
        saved.map(|unpublished| (None, unpublished))
    };
    let (made, unpublished) = match sent {
        Ok(saved) => saved,
        Err(failure) => return Ok(back_to_threads(&visit, &request, &asked, failure).await),
    };
    if is_new {
        forget_saved(&engine, &visit, Making::Panel, &id).await;
        asked.panel = made;
        asked.channel = None;
    }
    show_threads(&engine, &visit, request, &asked, is_new, |part| {
        match unpublished {
            None => saved_form(part),
            // Saved, but its message on Discord couldn't be changed.
            Some(why) => saying_failed(part, &why),
        }
    })
    .await
}

/// Writes the draft `id` as a panel, and gives the id it then has.
async fn add_panel(
    engine: &AEngine,
    visit: &Visit,
    id: &str,
    mut settings: Settings,
) -> Result<(Option<String>, Option<String>), Failure> {
    let draft = thread_drafts::open_draft(engine, &visit.member, Making::Panel, id).await?;
    settings.insert("buttons".to_string(), draft.rows.into());
    let panel = JsonBody(Value::Object(settings));
    let added = thread_panels::add(visit.engine(), Own(visit.member.clone()), panel);
    let answer = read_long_answer_or_say::<Value>(added).await;
    let answer = answer.map_err(|why| Failure::refused(StatusCode::BAD_REQUEST, &why))?;
    Ok((id_in(&answer, "panel"), None))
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
    let done = match change.as_str() {
        "publish" => published::publish_again(&engine, &visit.member, &id)
            .await
            .map(|_| ()),
        "delete" => published::remove_panel(&engine, &visit.member, &id).await,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    if let Err(failure) = done {
        return Ok(back_to_threads(&visit, &request, &asked, failure).await);
    }
    if change == "delete" {
        asked.panel = None;
        return show_threads(&engine, &visit, request, &asked, true, |part| part).await;
    }
    let published = panels_page::published(&visit, &id).await;
    show_threads(&engine, &visit, request, &asked, false, |part| {
        with_failure_message(part, &published)
    })
    .await
}
