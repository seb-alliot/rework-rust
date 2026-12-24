//! The reminders, and what the member pins to a list.
use runique::{http::request::Request as Page, prelude::*};

use super::{Then, answer, clock_of, named, planning_of, sent};
use crate::{TASKS, clock::read_field, read_browser_address};
use base::common::web::{request::JsonBody, response::Failure};
use guild_planning_reminders::{self as planning_reminders, formulaires::NewReminder};
use pages_core::dashboard::{
    shared::{
        answers::route_answers::path_with,
        forms::htmx_forms::{check_action, refused, why_refused},
        page::{
            list_pins,
            member_visit::{OwnVisit, Visit},
        },
    },
    staff::answers::answer_of_write,
};

/// `POST /planning/new/reminder`.
pub async fn add_reminder(
    engine: Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    remind(engine, visit, request, Then::Closes).await
}

/// `POST /planning/reminders`: about something of the planning, whose details stay open.
pub async fn add_reminder_about(
    engine: Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    remind(engine, visit, request, Then::Stays).await
}

async fn remind(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
    then: Then,
) -> Result<Response, Failure> {
    let form = sent!(NewReminder, visit, request);
    let clock = clock_of(&engine, &visit).await?;
    // The script that puts an invitation off gives the moment itself.
    let body = form.body(|sent| match DateTime::parse_from_rfc3339(sent) {
        Ok(moment) => Some(moment.with_timezone(&Utc)),
        Err(_) => read_field(sent).map(|time| clock.instant(time)),
    });
    let added = planning_reminders::create(visit.engine(), visit.member.clone(), JsonBody(body));
    let added = answer_of_write(added).await;
    answer(&engine, &visit, request, added, then).await
}

/// `POST /planning/reminders/{item_id}/delete`: from the details of what it is about, or
/// from its own.
pub async fn remove_reminder(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "item_id");
    let removed = answer_of_write(async {
        let reminder = path_with("reminder_id", &id)?;
        planning_reminders::remove(visit.engine(), visit.member.clone(), reminder).await
    })
    .await;
    let own = format!("reminder:{id}");
    let is_open = read_browser_address(&request.headers).open == Some(own);
    let then = if is_open { Then::Closes } else { Then::Stays };
    answer(&engine, &visit, request, removed, then).await
}

/// `POST /planning/tasks/{item_id}/pins/{list_id}`: the task in a doing list too.
pub async fn add_pin(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (id, list_id) = (named(&request, "item_id"), named(&request, "list_id"));
    let pinned = answer_of_write(list_pins::pin(&visit, &list_id, TASKS, &id)).await;
    answer(&engine, &visit, request, pinned, Then::Stays).await
}

/// `POST /planning/tasks/{item_id}/pins/{list_id}/{pin_id}/remove`.
pub async fn remove_pin(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (list_id, pin_id) = (named(&request, "list_id"), named(&request, "pin_id"));
    let removed = answer_of_write(list_pins::unpin(&visit, &list_id, &pin_id)).await;
    answer(&engine, &visit, request, removed, Then::Stays).await
}
