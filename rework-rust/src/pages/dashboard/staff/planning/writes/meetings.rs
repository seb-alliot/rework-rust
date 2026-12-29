//! The meetings, and what the member answers to them.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    Planned, Then, answer, clock_of, move_to, named, plan, planning_of, rename, sent, set_status,
};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    staff::answers::answer_of_write,
    visit::member_visit::{OwnVisit, Visit},
};
use forms_planning::{MeetingAnswer, MeetingDetails, MeetingRemoval};
use guild_core::access::Own;
use guild_staff::agenda::planned_meetings::{answers, changes};
use tools::{
    answers::route_answers::{path_with, query_in},
    forms::htmx_forms::{check_action, refused, why_refused},
};

/// `POST /planning/new/meeting`.
pub async fn add_meeting(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = sent!(MeetingDetails, visit, request);
    let clock = clock_of(&engine, &visit).await?;
    let there = clock.elsewhere(Some(form.zone()));
    let instant = |time| there.instant(time);
    let bodies = (0..form.times()).map(|index| form.body(index, &instant));
    plan(&engine, &visit, request, Planned::Meeting, bodies.collect()).await
}

/// `POST /planning/meetings/{item_id}`.
pub async fn change_meeting(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = sent!(MeetingDetails, visit, request);
    let clock = clock_of(&engine, &visit).await?;
    let there = clock.elsewhere(Some(form.zone()));
    let body = form.body(0, &|time| there.instant(time));
    let id = named(&request, "item_id");
    let changed = Planned::Meeting.change(&visit, &id, body).await;
    answer(&engine, &visit, request, changed, Then::Closes).await
}

/// `POST /planning/meetings/{item_id}/status/{status}`.
pub async fn set_meeting_status(
    engine: Extension<AEngine>,
    visit: OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    set_status(engine, visit, request, Planned::Meeting).await
}

/// `POST /planning/meetings/{item_id}/answer/{status}`: whether the member comes.
pub async fn answer_meeting(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let body = json!({ "status": named(&request, "status") });
    let given = give_answer(&visit, &request, body).await;
    answer(&engine, &visit, request, given, Then::Stays).await
}

/// `POST /planning/meetings/{item_id}/answer`: why the member doesn't.
pub async fn excuse_from_meeting(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = sent!(MeetingAnswer, visit, request);
    let given = give_answer(&visit, &request, form.body()).await;
    answer(&engine, &visit, request, given, Then::Stays).await
}

async fn give_answer(visit: &Visit, request: &Page, body: Value) -> Result<Value, Failure> {
    let id = named(request, "item_id");
    answer_of_write(async {
        let meeting = path_with("meeting_id", &id)?;
        let member = Own(visit.member.clone());
        answers::answer(visit.engine(), member, meeting, JsonBody(body)).await
    })
    .await
}

/// `POST /planning/meetings/{item_id}/delete`, with what goes with it.
pub async fn remove_meeting(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = sent!(MeetingRemoval, visit, request);
    let id = named(&request, "item_id");
    let along = format!("/?{}", form.query());
    let removed = answer_of_write(async {
        let meeting = path_with("meeting_id", &id)?;
        let along = query_in(&along)?;
        changes::remove(visit.engine(), Own(visit.member.clone()), meeting, along).await
    })
    .await;
    answer(&engine, &visit, request, removed, Then::Closes).await
}

/// `POST /planning/meetings/{item_id}/move`: new hours.
pub async fn move_meeting(
    engine: Extension<AEngine>,
    visit: OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    move_to(engine, visit, request, Planned::Meeting).await
}

/// `POST /planning/meetings/{item_id}/title`.
pub async fn rename_meeting(
    engine: Extension<AEngine>,
    visit: OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    rename(engine, visit, request, Planned::Meeting).await
}
