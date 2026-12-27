//! The steps of the board.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::here;
use crate::{PART, saved::Status, texts};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    staff::answers::{answer_of_write, from_bot, named, sent_form_and_values},
    visit::member_visit::{OwnVisit, Visit, render_page},
};
use guild_core::access::Own;
use guild_wellbeing::{self as wellbeing, formulaires::BoardStep};
use tools::{
    answers::route_answers::read_answer_or_why,
    forms::htmx_forms::{check_action, refused, telling_script},
    writing::translated_texts::{Texts, text, texts as translated},
};

const COLUMNS: &str = "pages/dashboard/staff/_wellbeing_columns.html";

/// What `COLUMNS` shows: the board with the steps as they are now.
#[derive(Serialize)]
struct ColumnsPart<'a> {
    board: crate::Board<'a>,
    here: String,
    text: Texts,
}

/// A step as the route takes it: a new one has no id yet.
#[derive(Serialize)]
struct Step {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    label: String,
}

async fn status_of(visit: &Visit) -> Result<Status, Failure> {
    let status = wellbeing::status::read(visit.engine(), visit.member.clone());
    read_answer_or_why(status).await.map_err(from_bot)
}

/// The steps of the board once `change` is made to them. They are read again first: the
/// route takes the whole list.
async fn write_steps(
    visit: &Visit,
    request: Page,
    change: impl FnOnce(&mut Vec<Step>),
) -> Result<Response, Failure> {
    let saved = async {
        let status = status_of(visit).await?;
        let steps = status.board_columns.into_iter();
        let mut steps: Vec<Step> = steps
            .map(|step| Step {
                id: Some(step.id),
                label: step.label,
            })
            .collect();
        change(&mut steps);
        let sent = answer_of_write(async {
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            let body = JsonBody(json!({ "columns": steps }));
            wellbeing::setup::customization_changes::write_columns(engine, member, body).await
        });
        sent.await?;
        status_of(visit).await
    };
    let status = match saved.await {
        Ok(status) => status,
        Err(failure) => return Ok(refused(&request, failure, &here(visit)).await),
    };
    let part = ColumnsPart {
        board: crate::Board::of(&status),
        here: here(visit),
        text: translated(texts::TEXTS),
    };
    let part = render_page(request, COLUMNS, None, PART, &part);
    let said = text("toast_wb_board_saved");
    // The cases of a step taken away are back under their status.
    let nothing = json!({});
    Ok(telling_script(
        part,
        Some(&said),
        "wb:steps-changed",
        &nothing,
    ))
}

/// The label of a step, or the refusal; `None` when it is left empty.
async fn step_label(request: &Page) -> Result<Option<String>, Failure> {
    let (_, mut body) = sent_form_and_values::<BoardStep>(request).await?;
    Ok(match body.remove("label") {
        Some(Value::String(label)) if !label.trim().is_empty() => Some(label),
        _ => None,
    })
}

/// `POST /wellbeing/columns/new`.
pub async fn add_step(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let label = match step_label(&request).await {
        Ok(Some(label)) => label,
        Ok(None) => return Ok(StatusCode::NO_CONTENT.into_response()),
        Err(failure) => return Ok(refused(&request, failure, &here(&visit)).await),
    };
    let add = |steps: &mut Vec<Step>| steps.push(Step { id: None, label });
    write_steps(&visit, request, add).await
}

/// `POST /wellbeing/columns/{column_id}`: its name. The route would drop a step
/// without any.
pub async fn rename_step(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let id = named(&request, "column_id");
    let label = match step_label(&request).await {
        Ok(Some(label)) => label,
        Ok(None) => return Ok(StatusCode::NO_CONTENT.into_response()),
        Err(failure) => return Ok(refused(&request, failure, &here(&visit)).await),
    };
    // A single step at most bears an id.
    let rename = |steps: &mut Vec<Step>| {
        let step = steps.iter_mut().find(|step| step.id.as_ref() == Some(&id));
        if let Some(step) = step {
            step.label = label;
        }
    };
    write_steps(&visit, request, rename).await
}

/// `POST /wellbeing/columns/{column_id}/remove`.
pub async fn remove_step(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    if let Err(failure) = check_action(&request).await {
        return Ok(refused(&request, failure, &here(&visit)).await);
    }
    let id = named(&request, "column_id");
    let remove = |steps: &mut Vec<Step>| steps.retain(|step| step.id.as_ref() != Some(&id));
    write_steps(&visit, request, remove).await
}
