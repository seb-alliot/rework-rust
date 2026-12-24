//! `/channels-management/auto-thread/panels/{panel_id}/buttons/{row}`: the buttons of a
//! panel. The bot writes the message of a published one again once the panel is saved.
//!
//! In a draft, one more is there at once. In a saved panel, it is a draft of its own
//! until it is saved with the questions it was given.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};
use std::ops::ControlFlow;

use super::super::{
    Asked, Tab,
    thread_drafts::without_id,
    thread_panels::{self as panels_page, Shown},
    writes::{finish, in_path},
};
use super::{
    Asker, NEW, RowState, Which, added_key, alter_at, draw, gone, ids, kept_as_it_is, put, rows_in,
    sent_row, settled, unread,
};
use crate::common::response::Failure;
use crate::formulaires::channels_management::{PanelButton, PanelQuestion};
use crate::guild::{
    access::Own,
    channels::{
        auto_threads::{Doing, enter},
        thread_drafts::{self, Draft, Making, is_draft},
        thread_panels::{
            buttons::{self, HeldPanel},
            overview,
        },
    },
};
use crate::pages::dashboard::shared::{
    htmx_forms::{check_action, refused, saved},
    member_visit::{OwnVisit, Visit},
    route_answers::read_long_answer_or_say,
};

const TEMPLATE: &str = "pages/dashboard/configuration/channels_management/_panel_button.html";
const BUTTONS: &str = "buttons";
pub(super) const QUESTIONS: &str = "fields";

pub async fn save_button(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    save(&engine, &visit, request, Asker::Button).await
}

async fn save(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asker: Asker,
) -> Result<Response, Failure> {
    let panel_id = in_path(&request, "panel_id");
    let (key, mut row, sent) = sent_row(&request, PanelButton::NAME, PanelButton::body).await;
    let done = match sent {
        // It stays a draft until its button is used, or its panel is saved.
        Ok(()) if asker == Asker::Change && key.starts_with(NEW) => {
            keep_new(engine, visit, (&panel_id, &key), &row).await
        }
        Ok(()) => store(engine, visit, &panel_id, &key, &row).await,
        Err(failure) => Err(failure),
    };
    // Once saved, a new one has another id.
    let mut id = String::new();
    let done = match done {
        Ok((at, saved)) => {
            id = saved;
            Ok(at)
        }
        Err(failure) => {
            // The questions it has are drawn under it all the same.
            let mut kept: Vec<Value> = if key.starts_with(NEW) {
                let drafts = thread_drafts::new_buttons_of(engine, &visit.member, &panel_id);
                drafts.await?.into_iter().flat_map(|one| one.rows).collect()
            } else if is_draft(&panel_id) {
                let making = Making::Panel;
                let draft = thread_drafts::opened(engine, &visit.member, making, &panel_id);
                draft.await?.rows
            } else {
                rows_in(&saved_panel(visit, &panel_id).await?[BUTTONS])
            };
            if let Some(at) = ids(&kept).iter().position(|id| *id == key) {
                row[QUESTIONS] = kept[at][QUESTIONS].take();
            }
            Err(failure)
        }
    };
    let asked = Asked {
        panel: Some(panel_id.clone()),
        ..Asked::default()
    };
    let back = asked.address(visit.guild_id(), Tab::AutoThread);
    let state = RowState::of(&panels_page::buttons_address(visit, &panel_id), &key);
    let is_done = done.is_ok();
    match settled(&request, &back, state, row, done).await {
        ControlFlow::Break(response) => Ok(response),
        ControlFlow::Continue(which) => {
            if let Some(kept) = kept_as_it_is(asker, is_done, true) {
                return Ok(kept);
            }
            let shown = match which {
                Which::Sent(row, state) => Shown::Sent(row, state),
                _ => Shown::Saved(id),
            };
            let part = show(visit, request, &panel_id, shown).await?;
            Ok(if is_done { saved(part) } else { part })
        }
    }
}

/// `POST …/{row}/{change}`: `up`, `down` or `delete`; `add` for one more, and `keep`
/// for the fields of one, once they are changed.
pub async fn change_button(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    let (key, change) = (in_path(&request, "row"), in_path(&request, "change"));
    if change == "keep" {
        // Its own form checks the token.
        return save(&engine, &visit, request, Asker::Change).await;
    }
    check_action(&request).await?;
    let panel_id = in_path(&request, "panel_id");
    if change == "add" {
        let id = add(&engine, &visit, &panel_id).await?;
        return show(&visit, request, &panel_id, Shown::Saved(id)).await;
    }
    let done = alter_saved(&engine, &visit, &panel_id, (&key, &change)).await;
    show_list(&engine, &visit, request, panel_id, done).await
}

/// Gives the id of the new one.
async fn add(engine: &AEngine, visit: &Visit, panel_id: &str) -> Result<String, Failure> {
    let mut button = panels_page::usual_button();
    if is_draft(panel_id) {
        let held = buttons::hold(engine, &visit.member, panel_id).await?;
        let mut rows = held.buttons();
        buttons::check_room(rows.len())?;
        let at = put(&mut rows, None, &button);
        let rows = held.save(engine, &visit.member, rows).await?;
        return Ok(ids(&rows).swap_remove(at));
    }
    let saved = rows_in(&saved_panel(visit, panel_id).await?[BUTTONS]).len();
    let new = thread_drafts::new_buttons_of(engine, &visit.member, panel_id).await?;
    buttons::check_room(saved + new.len())?;
    let id = added_key();
    button["id"] = id.clone().into();
    let draft = Draft {
        id: id.clone(),
        panel_id: Some(panel_id.to_string()),
        rows: vec![button],
        ..Draft::default()
    };
    thread_drafts::start(engine, &visit.member, Making::Button, draft).await?;
    Ok(id)
}

/// Keeps the new button `key` in its draft, and tells its place there, with its id.
async fn keep_new(
    engine: &AEngine,
    visit: &Visit,
    (panel_id, key): (&str, &str),
    row: &Value,
) -> Result<(usize, String), Failure> {
    let held = buttons::hold_new(engine, &visit.member, panel_id, key).await?;
    let mut rows = held.buttons();
    let at = ids(&rows).iter().position(|id| id == key);
    let at = put(&mut rows, Some(at.ok_or_else(gone)?), row);
    held.save(engine, &visit.member, rows).await?;
    Ok((at, key.to_string()))
}

/// The new one of `draft` is saved as `id`: it is a draft no more. Should that fail, it
/// goes by itself within the hour, and those started before it come last.
async fn forget_new(engine: &AEngine, visit: &Visit, draft: &Draft, id: &str) {
    let placed = thread_drafts::stay_before(engine, &visit.member, draft, id).await;
    let forgotten = thread_drafts::forget(engine, &visit.member, Making::Button, &draft.id).await;
    if placed.is_err() || forgotten.is_err() {
        tracing::warn!(
            id,
            "bouton enregistré, mais les brouillons ne sont pas à jour"
        );
    }
}

/// Holds the buttons the one `key` is among.
pub(super) async fn hold_with(
    engine: &AEngine,
    visit: &Visit,
    panel_id: &str,
    key: &str,
) -> Result<HeldPanel, Failure> {
    if key.starts_with(NEW) {
        buttons::hold_new(engine, &visit.member, panel_id, key).await
    } else {
        buttons::hold(engine, &visit.member, panel_id).await
    }
}

/// The panels as they are then, or why nothing changed.
pub(super) async fn show_list(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    panel_id: String,
    done: Result<(), Failure>,
) -> Result<Response, Failure> {
    let asked = Asked {
        panel: Some(panel_id),
        ..Asked::default()
    };
    if let Err(failure) = done {
        let back = asked.address(visit.guild_id(), Tab::AutoThread);
        return Ok(refused(&request, failure, &back).await);
    }
    finish(engine, visit, request, Tab::AutoThread, &asked, |part| part).await
}

/// Its questions are drawn under it.
#[derive(Serialize)]
struct ButtonForms {
    button: PanelButton,
    question: PanelQuestion,
}

async fn show(
    visit: &Visit,
    request: Page,
    panel_id: &str,
    shown: Shown,
) -> Result<Response, Failure> {
    let drawn = panels_page::one_button(visit, panel_id, shown)
        .await
        .ok_or_else(unread)?;
    let form = ButtonForms {
        button: request.form(PanelButton::NAME),
        question: request.form(PanelQuestion::NAME),
    };
    Ok(draw(request, TEMPLATE, form, drawn))
}

/// Tells where the button is once saved, with its id.
async fn store(
    engine: &AEngine,
    visit: &Visit,
    panel_id: &str,
    key: &str,
    row: &Value,
) -> Result<(usize, String), Failure> {
    let mut row = row.clone();
    let mut draft = None;
    if key.starts_with(NEW) {
        // Its questions were given to its draft.
        let drafts = thread_drafts::new_buttons_of(engine, &visit.member, panel_id).await?;
        let new = drafts.into_iter().find(|draft| draft.id == key);
        let new = new.ok_or_else(gone)?;
        let questions = new.rows.first().map(|button| button[QUESTIONS].clone());
        row[QUESTIONS] = questions.unwrap_or_default();
        draft = Some(new);
    }
    let held = buttons::hold(engine, &visit.member, panel_id).await?;
    let mut rows = held.buttons();
    let row_ids = ids(&rows);
    let at = match &draft {
        Some(draft) => {
            let at = draft.place_among(&row_ids);
            rows.insert(at, row);
            at
        }
        None => {
            let at = row_ids.iter().position(|id| id == key);
            put(&mut rows, Some(at.ok_or_else(gone)?), &row)
        }
    };
    let rows = held.save(engine, &visit.member, rows).await?;
    let id = ids(&rows).swap_remove(at);
    if let Some(draft) = draft {
        forget_new(engine, visit, &draft, &id).await;
    }
    Ok((at, id))
}

async fn alter_saved(
    engine: &AEngine,
    visit: &Visit,
    panel_id: &str,
    (key, change): (&str, &str),
) -> Result<(), Failure> {
    let held = hold_with(engine, visit, panel_id, key).await?;
    let mut rows = held.buttons();
    let row_keys = ids(&rows);
    alter_at(&mut rows, &row_keys, key, change)?;
    held.save(engine, &visit.member, rows).await.map(|_| ())
}

/// `buttons`, those of a saved panel, with the new ones of `drafts` where the page shows
/// them.
pub fn with_new_ones(mut buttons: Vec<Value>, drafts: &[Draft]) -> Vec<Value> {
    for draft in drafts {
        let at = draft.place_among(&ids(&buttons));
        let new = draft.rows.iter().cloned().map(without_id);
        buttons.splice(at..at, new);
    }
    buttons
}

/// The saved panel `id`.
pub async fn saved_panel(visit: &Visit, id: &str) -> Result<Value, Failure> {
    let read = overview::read(visit.engine(), Own(visit.member.clone()));
    let answer = read_long_answer_or_say::<Value>(read).await;
    let answer = answer.map_err(|why| Failure::refused(StatusCode::BAD_GATEWAY, &why))?;
    let mut panels = rows_in(&answer["panels"]).into_iter();
    let found = panels.find(|panel| panel["id"].as_str() == Some(id));
    found.ok_or_else(gone)
}
