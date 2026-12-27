//! The calls, and who may plan them.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{
    Then, answer, clock_of, move_by_bot, named, plan, planning_of, rename_by_bot, sent, tell_bot,
};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    staff::answers::answer_of_write,
    visit::member_visit::{OwnVisit, Visit},
};
use forms_planning::NewCall;
use guild_staff::{agenda::call_rights, formulaires::CallRights};
use tools::forms::htmx_forms::{check_action, refused, why_refused};

/// `POST /planning/new/call`.
pub async fn add_call(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = sent!(NewCall, visit, request);
    let clock = clock_of(&engine, &visit).await?;
    let instant = |time| clock.instant(time);
    let bodies = (0..form.times()).map(|index| form.body(index, &instant));
    plan(&engine, &visit, request, "calls", bodies.collect()).await
}

/// `POST /planning/calls/{item_id}/move`: the same.
pub async fn move_call(
    engine: Extension<AEngine>,
    visit: OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    move_by_bot(engine, visit, request, "calls").await
}

/// `POST /planning/calls/{item_id}/delete`.
pub async fn remove_call(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "item_id");
    let removed = tell_bot(&visit, Method::DELETE, "calls", &id, &json!({})).await;
    answer(&engine, &visit, request, removed, Then::Closes).await
}

/// `POST /planning/calls/rights`: who may plan a call.
pub async fn change_call_rights(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let form = sent!(CallRights, visit, request);
    let body = JsonBody(form.body());
    let changed = answer_of_write(call_rights::save_call_rights(
        visit.engine(),
        visit.member.clone(),
        body,
    ));
    let changed = changed.await;
    answer(&engine, &visit, request, changed, Then::Closes).await
}

/// `POST /planning/calls/{item_id}/title`.
pub async fn rename_call(
    engine: Extension<AEngine>,
    visit: OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    rename_by_bot(engine, visit, request, "calls").await
}
