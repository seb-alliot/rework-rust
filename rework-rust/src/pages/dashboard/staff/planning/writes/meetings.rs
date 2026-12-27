//! The meetings, and what the member answers to them.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    Then, answer, clock_of, move_by_bot, named, plan, planning_of, rename_by_bot, sent,
    set_status_by_bot, tell_bot,
};
use base_web::response::Failure;
use dashboard_frame::{
    staff::answers::from_bot,
    visit::member_visit::{OwnVisit, Visit},
};
use forms_planning::{MeetingAnswer, MeetingDetails, MeetingRemoval};
use tools::forms::htmx_forms::{check_action, refused, why_refused};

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
    plan(&engine, &visit, request, "meetings", bodies.collect()).await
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
    let changed = tell_bot(&visit, Method::PATCH, "meetings", &id, &body).await;
    answer(&engine, &visit, request, changed, Then::Closes).await
}

/// `POST /planning/meetings/{item_id}/status/{status}`.
pub async fn set_meeting_status(
    engine: Extension<AEngine>,
    visit: OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    set_status_by_bot(engine, visit, request, "meetings").await
}

/// `POST /planning/meetings/{item_id}/answer/{status}`: whether the member comes.
pub async fn answer_meeting(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let body = json!({ "status": named(&request, "status") });
    let given = give_answer(&visit, &request, &body).await;
    answer(&engine, &visit, request, given, Then::Stays).await
}

/// `POST /planning/meetings/{item_id}/answer`: why the member doesn't.
pub async fn excuse_from_meeting(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = sent!(MeetingAnswer, visit, request);
    let given = give_answer(&visit, &request, &form.body()).await;
    answer(&engine, &visit, request, given, Then::Stays).await
}

async fn give_answer(visit: &Visit, request: &Page, body: &Value) -> Result<Value, Failure> {
    let id = named(request, "item_id");
    let path = format!("/meetings/{}/rsvp", urlencoding::encode(&id));
    let given = visit.send_to_bot(Method::POST, &path, body).await;
    given.map_err(from_bot)
}

/// `POST /planning/meetings/{item_id}/delete`, with what goes with it.
pub async fn remove_meeting(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = sent!(MeetingRemoval, visit, request);
    let id = named(&request, "item_id");
    let path = format!("/meetings/{}?{}", urlencoding::encode(&id), form.query());
    let removed = visit.send_to_bot(Method::DELETE, &path, &json!({})).await;
    let removed = removed.map_err(from_bot);
    answer(&engine, &visit, request, removed, Then::Closes).await
}

/// `POST /planning/meetings/{item_id}/move`: new hours.
pub async fn move_meeting(
    engine: Extension<AEngine>,
    visit: OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    move_by_bot(engine, visit, request, "meetings").await
}

/// `POST /planning/meetings/{item_id}/title`.
pub async fn rename_meeting(
    engine: Extension<AEngine>,
    visit: OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    rename_by_bot(engine, visit, request, "meetings").await
}
