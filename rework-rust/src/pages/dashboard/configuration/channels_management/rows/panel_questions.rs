//! `…/auto-thread/panels/{panel_id}/buttons/{button_id}/questions/{row}`: what the form
//! of a button asks. Those of a button that isn't saved are kept with its draft.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};
use std::ops::ControlFlow;

use super::{
    super::{Asked, Tab, writes::in_path},
    Asker, NEW, RowState, Which, alter_at, draw, ids, insert, kept_as_it_is,
    panel_buttons::{QUESTIONS, hold_with, show_list},
    place_of_row, put_row, row_changed_meanwhile, rows_in, sent_row, settled,
};
use crate::threads::thread_panels as panels_page;
use base::common::web::response::Failure;
use formulaires::channels_management::PanelQuestion;
use guild_channels::threads::auto_threads::{Doing, enter};
use pages_core::dashboard::shared::{
    forms::htmx_forms::{check_action, saved_form},
    page::member_visit::{OwnVisit, Visit},
};

const TEMPLATE: &str = "pages/dashboard/configuration/channels_management/_panel_question.html";

/// `GET …/new`: one more.
pub async fn new_question(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    let list = list_of(&visit, &request);
    Ok(show(request, &list, Which::New, &[]))
}

pub async fn save_question(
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
    let (key, row, sent) = sent_row(&request, PanelQuestion::NAME, PanelQuestion::body).await;
    let done = match sent {
        Ok(()) => store(engine, visit, &request, (&key, &row)).await,
        Err(failure) => Err(failure),
    };
    let (done, rows) = match done {
        Ok((at, rows)) => (Ok(at), rows),
        Err(failure) => (Err(failure), Vec::new()),
    };
    let asked = Asked {
        panel: Some(in_path(&request, "panel_id")),
        ..Asked::default()
    };
    let back = asked.address(visit.guild_id(), Tab::AutoThread);
    let list = list_of(visit, &request);
    let state = RowState::of(&list, &key);
    let is_done = done.is_ok();
    match settled(&request, &back, state, row, done).await {
        ControlFlow::Break(response) => Ok(response),
        ControlFlow::Continue(which) => {
            if let Some(kept) = kept_as_it_is(asker, is_done, !key.starts_with(NEW)) {
                return Ok(kept);
            }
            let part = show(request, &list, which, &rows);
            let says_so = is_done && asker == Asker::Button;
            Ok(if says_so { saved_form(part) } else { part })
        }
    }
}

/// `POST …/{row}/{change}`: `up`, `down` or `delete`; `keep` for the fields of one,
/// once they are changed.
pub async fn change_question(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    if in_path(&request, "change") == "keep" {
        // Its own form checks the token.
        return save(&engine, &visit, request, Asker::Change).await;
    }
    check_action(&request).await?;
    let done = alter_saved(&engine, &visit, &request).await;
    let panel_id = in_path(&request, "panel_id");
    show_list(&engine, &visit, request, panel_id, done).await
}

fn list_of(visit: &Visit, request: &Page) -> String {
    let buttons = panels_page::buttons_address(visit, &in_path(request, "panel_id"));
    panels_page::questions_address(&buttons, &in_path(request, "button_id"))
}

/// `rows`: those saved, for the one `which` is among them.
fn show(request: Page, list: &str, which: Which, rows: &[Value]) -> Response {
    let drawn = panels_page::one_question(list, in_path(&request, "button_id"), which, rows);
    let form: PanelQuestion = request.form(PanelQuestion::NAME);
    draw(request, TEMPLATE, form, drawn)
}

fn button_at(buttons: &[Value], id: &str) -> Result<usize, Failure> {
    let mut ids = ids(buttons).into_iter();
    ids.position(|each| each == id)
        .ok_or_else(row_changed_meanwhile)
}

/// Tells where the question is once saved, among those of its button. A new one has its
/// id there.
async fn store(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    (key, row): (&str, &Value),
) -> Result<(usize, Vec<Value>), Failure> {
    let button_id = in_path(request, "button_id");
    let held = hold_with(engine, visit, &in_path(request, "panel_id"), &button_id).await?;
    let mut buttons = held.buttons();
    let button = button_at(&buttons, &button_id)?;
    let mut rows = rows_in(&buttons[button][QUESTIONS]);
    let row_ids = ids(&rows);
    let at = match place_of_row(&row_ids, key)? {
        Some(at) => put_row(&mut rows, Some(at), row),
        None => insert(&mut rows, &row_ids, request.get_query("after"), row),
    };
    buttons[button][QUESTIONS] = rows.into();
    let buttons = held.save(engine, &visit.member, buttons).await?;
    Ok((at, rows_in(&buttons[button][QUESTIONS])))
}

async fn alter_saved(engine: &AEngine, visit: &Visit, request: &Page) -> Result<(), Failure> {
    let (key, change) = (in_path(request, "row"), in_path(request, "change"));
    let button_id = in_path(request, "button_id");
    let held = hold_with(engine, visit, &in_path(request, "panel_id"), &button_id).await?;
    let mut buttons = held.buttons();
    let button = button_at(&buttons, &button_id)?;
    let mut rows = rows_in(&buttons[button][QUESTIONS]);
    let row_keys = ids(&rows);
    alter_at(&mut rows, &row_keys, &key, &change)?;
    buttons[button][QUESTIONS] = rows.into();
    held.save(engine, &visit.member, buttons).await.map(|_| ())
}
