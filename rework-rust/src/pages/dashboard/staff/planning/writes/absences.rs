//! The absences, and whether they must be accepted.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{Then, answer, clock_of, named, plan, planning_of, sent, set_status_by_bot};
use base::common::web::{request::JsonBody, response::Failure};
use formulaires::planning::NewAbsence;
use guild_absences as absences;
use guild_core::access::Own;
use pages_core::dashboard::{
    shared::{
        answers::route_answers::path_with,
        forms::htmx_forms::{check_action, refused, why_refused},
        page::member_visit::OwnVisit,
    },
    staff::answers::answer_of_write,
};

/// `POST /planning/new/absence`: the member's own.
pub async fn add_absence(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = sent!(NewAbsence, visit, request);
    let clock = clock_of(&engine, &visit).await?;
    let user_id = visit.member.session.user_id.as_str();
    let body = form.body(user_id, &|time| clock.instant(time));
    plan(&engine, &visit, request, "absences", vec![body]).await
}

/// `POST /planning/absences/{item_id}/status/{status}`.
pub async fn set_absence_status(
    engine: Extension<AEngine>,
    visit: OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    set_status_by_bot(engine, visit, request, "absences").await
}

/// `POST /planning/absences/{item_id}/delete`.
pub async fn remove_absence(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "item_id");
    let removed = answer_of_write(async {
        let absence = path_with("absence_id", &id)?;
        absences::remove(visit.engine(), Own(visit.member.clone()), absence).await
    })
    .await;
    answer(&engine, &visit, request, removed, Then::Closes).await
}

/// `POST /planning/absences/approval/{is_on}`: `on` when each one has to be accepted.
pub async fn change_approval(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let is_on = named(&request, "is_on") == "on";
    let changed = answer_of_write(absences::write_approval(
        visit.engine(),
        Own(visit.member.clone()),
        JsonBody(json!({ "requireApproval": is_on })),
    ));
    let changed = changed.await;
    answer(&engine, &visit, request, changed, Then::Stays).await
}
