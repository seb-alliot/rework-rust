//! The polls of the staff.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Done, Then, answer, clock_of, instant, words};
use crate::staff_management::polls;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    staff::answers::{answer_of_write, named, sent_form_and_values},
    visit::member_visit::{OwnVisit, Visit},
};
use guild_core::access::Own;
use guild_staff::{
    agenda::{new_poll, polls as poll_routes},
    formulaires::NewPoll,
};
use tools::writing::clock::read_field;
use tools::{answers::route_answers::path_with, forms::htmx_forms::check_action};

/// `POST /staff-management/new/poll`: the open ones are then shown.
pub async fn add_poll(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let done: Result<Done, Failure> = async {
        let (_, mut body) = sent_form_and_values::<NewPoll>(&request).await?;
        if let Some(end) = read_field(words(&body, "closesAt")) {
            let clock = clock_of(&engine, &visit).await?;
            body.insert("closesAt".into(), instant(clock.instant(end)));
        }
        let body = JsonBody(Value::Object(body));
        answer_of_write(new_poll::open(visit.engine(), visit.member.clone(), body)).await?;
        Ok(Done {
            then: Then::Asks(polls::OPEN_ONES.to_owned()),
            ..Done::quietly()
        })
    }
    .await;
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/polls/{poll_id}/close`.
pub async fn close_poll(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "poll_id");
    let closed = answer_of_write(async {
        let poll = path_with("poll_id", &id)?;
        poll_routes::close(visit.engine(), visit.member.clone(), poll).await
    })
    .await;
    let done = closed.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}

/// `POST /staff-management/polls/{poll_id}/vote/{option_id}`.
pub async fn vote(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let body = json!({
        "pollId": named(&request, "poll_id"),
        "optionId": named(&request, "option_id"),
    });
    let cast = answer_of_write(async {
        let member = Own(visit.member.clone());
        poll_routes::cast_vote(visit.engine(), member, JsonBody(body)).await
    })
    .await;
    let done = cast.map(|_| Done::quietly());
    answer(&engine, &visit, request, done).await
}
