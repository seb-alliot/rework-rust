//! The buttons of a panel, saved or drafted.
use runique::prelude::{serde_json::Value, *};

use super::{QUESTIONS, hold_with};
use crate::{
    rows::{NEW, alter_at, ids, put_row, row_changed_meanwhile, rows_in},
    threads::thread_drafts::without_id,
};
use base::common::web::response::Failure;
use guild_channels::threads::{
    thread_drafts::{self, Draft, Making},
    thread_panels::{buttons, overview},
};
use guild_core::access::Own;
use pages_core::dashboard::shared::{
    answers::route_answers::read_long_answer_or_say, page::member_visit::Visit,
};

/// Keeps the new button `key` in its draft, and tells its place there, with its id.
pub(super) async fn keep_new(
    engine: &AEngine,
    visit: &Visit,
    (panel_id, key): (&str, &str),
    row: &Value,
) -> Result<(usize, String), Failure> {
    let held = buttons::hold_new(engine, &visit.member, panel_id, key).await?;
    let mut rows = held.buttons();
    let at = ids(&rows).iter().position(|id| id == key);
    let at = put_row(&mut rows, Some(at.ok_or_else(row_changed_meanwhile)?), row);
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

/// Tells where the button is once saved, with its id.
pub(super) async fn store(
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
        let new = new.ok_or_else(row_changed_meanwhile)?;
        let questions = new.rows.first().map(|button| button[QUESTIONS].clone());
        row[QUESTIONS] = questions.unwrap_or_default();
        draft = Some(new);
    }
    let held = buttons::hold_panel(engine, &visit.member, panel_id).await?;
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
            put_row(&mut rows, Some(at.ok_or_else(row_changed_meanwhile)?), &row)
        }
    };
    let rows = held.save(engine, &visit.member, rows).await?;
    let id = ids(&rows).swap_remove(at);
    if let Some(draft) = draft {
        forget_new(engine, visit, &draft, &id).await;
    }
    Ok((at, id))
}

pub(super) async fn alter_saved(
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
pub fn with_draft_buttons(mut buttons: Vec<Value>, drafts: &[Draft]) -> Vec<Value> {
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
    found.ok_or_else(row_changed_meanwhile)
}
