//! `POST …/channels-management/auto-thread/{rules|panels}/{id}/{change}` for the one a
//! member is still making: `start` a new one, `keep` its fields as they write them, or
//! `delete` it. Its rows have the addresses of the others (`rows/`), and it is saved
//! as the others are (`writes.rs`).
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, from_value, json},
        *,
    },
    serde::de::DeserializeOwned,
};

use super::{auto_threads::NEW, thread_panels::usual_button};
use crate::{
    Asked,
    writes::{back_to_threads, sent_settings, show_threads},
};
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::visit::member_visit::Visit;
use guild_channels::threads::{
    auto_threads::{Doing, enter, naming_rules::HeldConfig},
    thread_drafts::{self, Draft, Making, is_draft, new_draft_id},
    thread_panels::buttons,
};
use tools::{
    forms::htmx_forms::{check_action, check_token},
    writing::translated_texts::text,
};

/// Whether `id`, in an address, is for [`change`].
pub(crate) fn is_unsaved(id: &str) -> bool {
    id == NEW || is_draft(id)
}

pub(crate) async fn change(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    mut asked: Asked,
    making: Making,
    (id, change): (&str, &str),
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    if change == "keep" {
        // Sent with the settings: their form would say something else of an old token.
        check_token(&request)?;
    } else {
        check_action(&request).await?;
    }
    let done = match change {
        "start" => start(engine, visit, &asked, making).await.map(Some),
        "keep" => {
            return match keep(engine, visit, &request, making, id).await {
                Ok(false) => Ok(StatusCode::NO_CONTENT.into_response()),
                Ok(true) => show_threads(engine, visit, request, &asked, false, |part| part).await,
                Err(failure) => Ok(back_to_threads(visit, &request, &asked, failure).await),
            };
        }
        "delete" => {
            let removal = thread_drafts::forget(engine, &visit.member, making, id);
            removal.await.map(|()| None)
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let shown = match done {
        Ok(shown) => shown,
        Err(failure) => return Ok(back_to_threads(visit, &request, &asked, failure).await),
    };
    match making {
        Making::Rules => asked.config = shown,
        _ => asked.panel = shown,
    }
    asked.channel = None;
    show_threads(engine, visit, request, &asked, true, |part| part).await
}

/// Gives the id of the new one, which takes the channel of the one that was shown.
async fn start(
    engine: &AEngine,
    visit: &Visit,
    asked: &Asked,
    making: Making,
) -> Result<String, Failure> {
    let channel = asked.channel.clone().filter(|id| is_discord_id(id));
    let mut settings = Map::from_iter([("channelId".to_string(), json!(channel))]);
    let texts: &[(&str, &str)] = match making {
        Making::Rules => &[("name", "at_default_name")],
        _ => &[
            ("name", "tp_default_name"),
            ("title", "tp_default_title"),
            ("description", "tp_default_description"),
        ],
    };
    for (name, usual) in texts {
        settings.insert((*name).to_string(), text(usual).into());
    }
    let rows = match making {
        Making::Rules => Vec::new(),
        _ => buttons::checked(&[usual_button()])?,
    };
    let draft = Draft {
        id: new_draft_id(),
        settings,
        rows,
        ..Draft::default()
    };
    let draft = thread_drafts::start(engine, &visit.member, making, draft).await?;
    Ok(draft.id)
}

/// Whether its rows were replaced: the page then draws them again.
async fn keep(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    making: Making,
    id: &str,
) -> Result<bool, Failure> {
    let mut settings = sent_settings(request).await?;
    let mut held = thread_drafts::hold_draft(engine, &visit.member, making, id).await?;
    let rules = settings.remove("namingRules");
    held.take(settings);
    let (Making::Rules, Some(Value::Array(rules))) = (making, rules) else {
        held.save().await?;
        return Ok(false);
    };
    let rules = rules.into_iter().map(without_id).collect();
    let held = HeldConfig::Draft(held);
    held.save(engine, &visit.member, rules).await?;
    Ok(true)
}

/// The rules of `draft` that name the threads, as they are saved.
pub(crate) fn rules_to_save(draft: Draft) -> Value {
    draft.rows.into_iter().map(without_id).collect()
}

/// `row`, which had an id of its own until it is saved.
pub(crate) fn without_id(mut row: Value) -> Value {
    if let Some(row) = row.as_object_mut() {
        row.remove("id");
    }
    row
}

/// `usual` with the settings of `draft`, but for those that can't be read: a number
/// being written, for one.
pub(crate) fn with_settings<T: DeserializeOwned>(
    usual: Map<String, Value>,
    draft: &Draft,
) -> Option<T> {
    let mut read = Value::Object(usual);
    for (name, value) in &draft.settings {
        let before = read.as_object_mut()?.insert(name.clone(), value.clone());
        if T::deserialize(&read).is_err() {
            let settings = read.as_object_mut()?;
            match before {
                Some(before) => settings.insert(name.clone(), before),
                None => settings.remove(name),
            };
        }
    }
    from_value(read).ok()
}
