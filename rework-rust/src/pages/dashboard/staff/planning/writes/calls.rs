//! The calls, and who may plan them.
use runique::{http::request::Request as Page, prelude::*};

use super::{Planned, Then, answer, clock_of, move_to, named, plan, planning_of, rename, sent};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    staff::answers::answer_of_write,
    visit::member_visit::{OwnVisit, Visit},
};
use forms_planning::NewCall;
use guild_core::access::Own;
use guild_staff::{
    agenda::{call_rights, planned_calls},
    formulaires::CallRights,
};
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{check_action, refused, why_refused},
};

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
    plan(&engine, &visit, request, Planned::Call, bodies.collect()).await
}

/// `POST /planning/calls/{item_id}/move`: the same.
pub async fn move_call(
    engine: Extension<AEngine>,
    visit: OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    move_to(engine, visit, request, Planned::Call).await
}

/// `POST /planning/calls/{item_id}/delete`.
pub async fn remove_call(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "item_id");
    let removed = answer_of_write(async {
        let call = path_with("call_id", &id)?;
        planned_calls::changes::remove(visit.engine(), Own(visit.member.clone()), call).await
    })
    .await;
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
    rename(engine, visit, request, Planned::Call).await
}
