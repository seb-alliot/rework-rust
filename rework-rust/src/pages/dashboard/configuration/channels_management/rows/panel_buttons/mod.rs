//! `/channels-management/auto-thread/panels/{panel_id}/buttons/{row}`: the buttons of a
//! panel. The bot writes the message of a published one again once the panel is saved.
//!
//! In a draft, one more is there at once. In a saved panel, it is a draft of its own
//! until it is saved with the questions it was given.
mod saved_buttons;

use std::ops::ControlFlow;

use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{
    super::{
        Asked, Tab,
        writes::{finish, in_path},
    },
    Asker, NEW, RowState, Which, added_key, draw, ids, kept_as_it_is, put_row, rows_in, sent_row,
    settled, unread,
};
use crate::threads::thread_panels::{self as panels_page, Shown};
use base::common::web::response::Failure;
use formulaires::channels_management::{PanelButton, PanelQuestion};
use guild_channels::threads::{
    auto_threads::{Doing, enter},
    thread_drafts::{self, Draft, Making, is_draft},
    thread_panels::buttons::{self, HeldPanel},
};
use pages_core::dashboard::shared::{
    forms::htmx_forms::{check_action, refused, saved_form},
    page::member_visit::{OwnVisit, Visit},
};
use saved_buttons::{alter_saved, keep_new, store};

pub use saved_buttons::{saved_panel, with_draft_buttons};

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
                let draft = thread_drafts::open_draft(engine, &visit.member, making, &panel_id);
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
            Ok(if is_done { saved_form(part) } else { part })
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
        let held = buttons::hold_panel(engine, &visit.member, panel_id).await?;
        let mut rows = held.buttons();
        buttons::check_room(rows.len())?;
        let at = put_row(&mut rows, None, &button);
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
        buttons::hold_panel(engine, &visit.member, panel_id).await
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
