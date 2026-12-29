//! The polls about a date, and the hours the staff is free. Each answers with its own
//! part of the window, which stays open over the planning.
use std::collections::HashSet;

use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::{clock_of, planning_of};
use crate::{
    NAME, PATH,
    address::{Address, Asked},
    answer::Staff,
    clock::read_field,
    team_times::{
        availability::{self, CommonHours},
        date_polls::{self, Polls, ShownPolls},
    },
    texts::TEXTS,
};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    staff::answers::{answer_of_write, named, sent_form_and_values},
    visit::member_visit::{OwnVisit, Visit, render_page},
};
use forms_planning::{DatePollAnswer, FreeHours, NewDatePoll};
use guild_core::access::Own;
use guild_staff::{agenda, team::members};
use tools::{
    answers::route_answers::{path_with, read_answer},
    forms::htmx_forms::{
        check_token, is_from_htmx, leaving_for, refused, saved_form, with_failure_message,
    },
    page::page_links::link_to,
    writing::translated_texts::{Texts, text, texts},
};

const PART: &str = "pages/dashboard/staff/planning_team_times.html";

/// What `planning_team_times.html` shows: one of the two.
#[derive(Serialize)]
struct TeamTimes<'a> {
    polls: Option<ShownPolls<'a>>,
    common: Option<CommonHours>,
    text: Texts,
}

/// The polls as they are after what was `done`.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    done: Result<Value, Failure>,
) -> Result<Response, Failure> {
    if let Err(failure) = done {
        return Ok(refused(&request, failure, &planning_of(visit)).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(leaving_for(&request, &planning_of(visit)));
    }
    let clock = clock_of(engine, visit).await?;
    let nothing = Asked::default();
    let address = Address::of(link_to(visit.guild_id(), PATH), &nothing, clock.today());
    let staff = members::read(visit.engine(), visit.member.clone());
    let staff: Staff = read_answer(staff).await.unwrap_or_default();
    let part = TeamTimes {
        polls: Some(date_polls::shown(visit, &address, &clock, &staff).await),
        common: None,
        text: texts(TEXTS),
    };
    Ok(render_page(request, PART, None, NAME, &part))
}

/// `POST /planning/date-polls`: who is invited is told.
pub async fn add_date_poll(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let added = async {
        let (_, mut body) = sent_form_and_values::<NewDatePoll>(&request).await?;
        let clock = clock_of(&engine, &visit).await?;
        if let Some(slots) = body.get_mut("slots").and_then(Value::as_array_mut) {
            for slot in slots {
                let time = slot.as_str().and_then(read_field);
                *slot = json!(time.map(|time| clock.instant(time)));
            }
        }
        let body = JsonBody(Value::Object(body));
        let member = Own(visit.member.clone());
        answer_of_write(agenda::new_date_poll::open(visit.engine(), member, body)).await
    }
    .await;
    answer(&engine, &visit, request, added).await
}

/// Writes the answer of the button, which only changes one time.
async fn vote(visit: &Visit, request: &Page) -> Result<Value, Failure> {
    let (_, sent) = sent_form_and_values::<DatePollAnswer>(request).await?;
    let id = named(request, "poll_id");
    let given = ["yes", "maybe", "no"].into_iter().find_map(|answer| {
        let slot = sent.get(answer)?.as_str()?;
        Some((answer, slot.parse::<DateTime<Utc>>().ok()?))
    });
    let polls = Polls::read(visit).await.polls;
    let poll = polls.into_iter().find(|poll| poll.id == id);
    let (Some((answer, slot)), Some(poll)) = (given, poll) else {
        return Err(Failure::refused(
            StatusCode::BAD_REQUEST,
            &text("save_failed"),
        ));
    };
    let [yes, maybe] = poll.answers_with(&visit.member.session.user_id, slot, answer);
    let body = JsonBody(json!({ "yes": yes, "maybe": maybe }));
    answer_of_write(async {
        let poll = path_with("poll_id", &id)?;
        agenda::date_polls::vote(visit.engine(), Own(visit.member.clone()), poll, body).await
    })
    .await
}

/// `POST /planning/date-polls/{poll_id}/votes`.
pub async fn vote_on_date(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let voted = vote(&visit, &request).await;
    answer(&engine, &visit, request, voted).await
}

/// `POST /planning/date-polls/{poll_id}/close`: it plans the meeting or the call.
pub async fn close_date_poll(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let closed = async {
        let (_, sent) = sent_form_and_values::<DatePollAnswer>(&request).await?;
        let body = Map::from_iter([("slot".to_owned(), json!(sent.get("slot")))]);
        let id = named(&request, "poll_id");
        answer_of_write(async {
            let poll = path_with("poll_id", &id)?;
            let body = JsonBody(Value::Object(body));
            agenda::new_date_poll::close(visit.engine(), Own(visit.member.clone()), poll, body)
                .await
        })
        .await
    }
    .await;
    let is_closed = closed.is_ok();
    let part = answer(&engine, &visit, request, closed).await?;
    Ok(if is_closed {
        with_failure_message(part, &text("dpoll_closed_done"))
    } else {
        part
    })
}

/// `POST /planning/date-polls/{poll_id}/delete`.
pub async fn remove_date_poll(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let id = named(&request, "poll_id");
    let removed = answer_of_write(async {
        let poll = path_with("poll_id", &id)?;
        agenda::date_polls::remove(visit.engine(), Own(visit.member.clone()), poll).await
    })
    .await;
    answer(&engine, &visit, request, removed).await
}

/// `POST /planning/availability`: the member's own hours, which the page shows already.
pub async fn save_availability(
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let saved = async {
        let (_, sent) = sent_form_and_values::<FreeHours>(&request).await?;
        let cells = sent.get("cells").and_then(Value::as_array);
        let cells = cells.into_iter().flatten().filter_map(Value::as_str);
        let cells: Vec<i64> = cells.filter_map(|cell| cell.parse().ok()).collect();
        let body = JsonBody(json!({ "cells": cells }));
        answer_of_write(agenda::availability::save(
            visit.engine(),
            Own(visit.member.clone()),
            body,
        ))
        .await
    }
    .await;
    Ok(match saved {
        Ok(_) if is_from_htmx(&request.headers) => {
            saved_form(StatusCode::NO_CONTENT.into_response())
        }
        Ok(_) => leaving_for(&request, &planning_of(&visit)),
        Err(failure) => refused(&request, failure, &planning_of(&visit)).await,
    })
}

/// `GET /planning/availability/team?people=…&cells=…`: when all of `people` are free.
/// `cells`: what the member painted, saved or not.
pub async fn team_availability(
    Extension(engine): Extension<AEngine>,
    Query(asked): Query<Vec<(String, String)>>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let (mut people, mut painted) = (Vec::new(), HashSet::new());
    for (name, value) in asked {
        match name.as_str() {
            "people" => people.push(value),
            "cells" => painted.extend(value.parse::<i64>()),
            _ => {}
        }
    }
    let clock = clock_of(&engine, &visit).await?;
    let part = TeamTimes {
        polls: None,
        common: Some(availability::common(&visit, &clock, &people, painted).await),
        text: texts(TEXTS),
    };
    Ok(render_page(request, PART, None, NAME, &part))
}
