//! The tasks.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Then, answer, clock_of, named, plan, planning_of, sent};
use base::common::web::{request::JsonBody, response::Failure};
use formulaires::planning::{ItemMove, NewTask};
use guild_staff::agenda::tasks;
use pages_core::dashboard::{
    shared::{
        answers::route_answers::path_with,
        forms::htmx_forms::{check_action, refused, why_refused},
        page::member_visit::{OwnVisit, Visit},
    },
    staff::answers::answer_of_write,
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
