//! The tasks.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Then, answer, clock_of, named, plan, planning_of, sent};
use crate::clock::read_field;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    staff::answers::{answer_of_write, sent_form_and_values},
    visit::member_visit::{OwnVisit, Visit},
};
use forms_planning::{ItemFields, ItemMove, NewTask};
use guild_staff::agenda::tasks;
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{check_action, refused, why_refused},
};

/// `POST /planning/new/task`, and `POST /planning/tasks` beside the planning.
pub async fn add_task(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = sent!(NewTask, visit, request);
    let clock = clock_of(&engine, &visit).await?;
    let body = form.body(&|time| clock.instant(time));
    plan(&engine, &visit, request, "tasks", vec![body]).await
}

/// Writes `body` in the task of the address.
async fn change_task(visit: &Visit, request: &Page, body: Value) -> Result<Value, Failure> {
    let id = named(request, "item_id");
    answer_of_write(async {
        let task = path_with("task_id", &id)?;
        tasks::change(visit.engine(), visit.member.clone(), task, JsonBody(body)).await
    })
    .await
}

/// `POST /planning/tasks/{item_id}/status/{status}`.
pub async fn set_task_status(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let body = json!({ "status": named(&request, "status") });
    let changed = change_task(&visit, &request, body).await;
    answer(&engine, &visit, request, changed, Then::Stays).await
}

/// `POST /planning/tasks/{item_id}/move`: its day, and whose it is.
pub async fn move_task(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let form = sent!(ItemMove, visit, request);
    let clock = clock_of(&engine, &visit).await?;
    let body = form.task(&|time| clock.instant(time));
    let moved = change_task(&visit, &request, body).await;
    answer(&engine, &visit, request, moved, Then::Stays).await
}

/// `POST /planning/tasks/{item_id}/fields`: the field of its sheet that was changed.
pub async fn change_task_field(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let changed = async {
        let (_, mut body) = sent_form_and_values::<ItemFields>(&request).await?;
        if let Some(due) = body.get_mut("dueDate") {
            let clock = clock_of(&engine, &visit).await?;
            let time = due.as_str().and_then(read_field);
            *due = json!(time.map(|time| clock.instant(time)));
        }
        change_task(&visit, &request, Value::Object(body)).await
    }
    .await;
    answer(&engine, &visit, request, changed, Then::Stays).await
}

/// `POST /planning/tasks/{item_id}/length/{minutes}`.
pub async fn set_task_length(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let minutes: Option<i64> = request.get_path_as("minutes");
    let changed = change_task(&visit, &request, json!({ "durationMinutes": minutes })).await;
    answer(&engine, &visit, request, changed, Then::Stays).await
}

/// `POST /planning/tasks/{item_id}/undated`: back among those with no day.
pub async fn undate_task(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let changed = change_task(&visit, &request, json!({ "dueDate": null })).await;
    answer(&engine, &visit, request, changed, Then::Stays).await
}

/// `POST /planning/tasks/{item_id}/delete`.
pub async fn remove_task(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "item_id");
    let removed = answer_of_write(async {
        let task = path_with("task_id", &id)?;
        tasks::remove(visit.engine(), visit.member.clone(), task).await
    })
    .await;
    answer(&engine, &visit, request, removed, Then::Closes).await
}
