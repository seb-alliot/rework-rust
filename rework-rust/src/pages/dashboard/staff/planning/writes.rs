//! What the planning changes. The bot plans the meetings, the calls, the absences and
//! the new tasks, which it tells Discord; the rest is written here. Each route checks by
//! itself who may write.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    CONTENT, NAME, PATH, TASKS, asked_from,
    clock::{Clock, read_field},
    load,
};
use crate::{
    bot::relay::Refusal,
    common::{request::JsonBody, response::Failure},
    formulaires::{
        planning::{
            ItemMove, MeetingAnswer, MeetingDetails, MeetingRemoval, NewAbsence, NewCall,
            NewServerEvent, NewTask,
        },
        planning_reminders::NewReminder,
        staff::CallRights,
    },
    guild::{
        absences,
        access::Own,
        planning_reminders,
        staff::{call_rights, tasks},
    },
    pages::dashboard::{
        shared::{
            htmx_forms::{
                check_action, is_from_htmx, leaving_for, moved_to, refused, saved, saying_failed,
                why_refused,
            },
            list_pins,
            member_visit::{OwnVisit, Visit, render_page},
            page_links::link_to,
            route_answers::path_with,
            translated_texts::text_with,
        },
        staff::answers::{from_bot, written},
    },
};

/// What becomes of what is open over the page once it is written.
#[derive(Clone, Copy, PartialEq)]
enum Then {
    Closes,
    Stays,
}

/// The form `F` as it was sent, or the answer that says why it is refused.
macro_rules! sent {
    ($form:ty, $visit:expr, $request:expr) => {
        match ValidationForm::try_form($request.form::<$form>(<$form>::NAME), &$request).await {
            Ok(form) => form.into_form(),
            Err(form) => {
                let failure = why_refused(form.forms());
                return Ok(refused(&$request, failure, &planning_of(&$visit)).await);
            }
        }
    };
}

fn planning_of(visit: &Visit) -> String {
    link_to(visit.guild_id(), PATH)
}

/// What the address calls `name`.
fn named(request: &Page, name: &str) -> String {
    request.get_path(name).unwrap_or_default().to_owned()
}

async fn clock_of(engine: &AEngine, visit: &Visit) -> Result<Clock, Failure> {
    Ok(Clock {
        zone: visit.timezone(engine).await?,
        now: Utc::now(),
    })
}

/// Has the bot write `body` in `{kind}/{id}`.
async fn tell_bot(
    visit: &Visit,
    method: Method,
    kind: &str,
    id: &str,
    body: &Value,
) -> Result<Value, Failure> {
    let path = format!("/{kind}/{}", urlencoding::encode(id));
    let answer = visit.send_to_bot(method, &path, body).await;
    answer.map_err(from_bot)
}

/// The planning as it is after what was `done`, at the address the browser is at.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    done: Result<Value, Failure>,
    then: Then,
) -> Result<Response, Failure> {
    match done {
        Ok(_) => Ok(saved(shown(engine, visit, request, then).await?)),
        Err(failure) => Ok(refused(&request, failure, &planning_of(visit)).await),
    }
}

async fn shown(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    then: Then,
) -> Result<Response, Failure> {
    let asked = asked_from(&request.headers);
    let closes = then == Then::Closes && asked.opens();
    let asked = if closes { asked.closed() } else { asked };
    let Some((_, page)) = load(engine, visit, &asked).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    // Sent without htmx, or the planning can't be drawn any more.
    if !is_from_htmx(&request.headers) || page.content.is_none() {
        return Ok(leaving_for(&request, &page.here));
    }
    let here = page.here.clone();
    let part = render_page(request, CONTENT, None, NAME, &page);
    Ok(if closes { moved_to(part, &here) } else { part })
}

/// Has the bot plan each of `bodies` in `kind`. One refused after others went through
/// stops there, and says how many are.
async fn plan(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    kind: &str,
    bodies: Vec<Value>,
) -> Result<Response, Failure> {
    let path = format!("/{kind}");
    for (done, body) in bodies.iter().enumerate() {
        let sent: Result<Value, Refusal> = visit.send_to_bot(Method::POST, &path, body).await;
        let Err(refusal) = sent else {
            continue;
        };
        if done == 0 {
            let failure = from_bot(refusal);
            return Ok(refused(&request, failure, &planning_of(visit)).await);
        }
        let said = text_with(
            "planning_err_repeat_partial",
            &[("done", &done.to_string())],
        );
        let part = shown(engine, visit, request, Then::Closes).await?;
        return Ok(saying_failed(part, &said));
    }
    answer(engine, visit, request, Ok(Value::Null), Then::Closes).await
}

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

/// `POST /planning/new/server_event`: on Discord too, which only the bot does.
pub async fn add_server_event(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let form = sent!(NewServerEvent, visit, request);
    let clock = clock_of(&engine, &visit).await?;
    let body = form.body(&|time| clock.instant(time));
    plan(&engine, &visit, request, "events", vec![body]).await
}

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
    let added = written(added).await;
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
    let removed = written(async {
        let reminder = path_with("reminder_id", &id)?;
        planning_reminders::remove(visit.engine(), visit.member.clone(), reminder).await
    })
    .await;
    let own = format!("reminder:{id}");
    let is_open = asked_from(&request.headers).open == Some(own);
    let then = if is_open { Then::Closes } else { Then::Stays };
    answer(&engine, &visit, request, removed, then).await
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

/// `POST /planning/absences/{item_id}/status/{status}`.
pub async fn set_absence_status(
    engine: Extension<AEngine>,
    visit: OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    set_status_by_bot(engine, visit, request, "absences").await
}

async fn set_status_by_bot(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
    kind: &str,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "item_id");
    let body = json!({ "status": named(&request, "status") });
    let changed = tell_bot(&visit, Method::PATCH, kind, &id, &body).await;
    answer(&engine, &visit, request, changed, Then::Stays).await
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

/// `POST /planning/calls/{item_id}/move`: the same.
pub async fn move_call(
    engine: Extension<AEngine>,
    visit: OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    move_by_bot(engine, visit, request, "calls").await
}

async fn move_by_bot(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
    kind: &str,
) -> Result<Response, Failure> {
    let form = sent!(ItemMove, visit, request);
    let clock = clock_of(&engine, &visit).await?;
    let id = named(&request, "item_id");
    let body = form.hours(&|time| clock.instant(time));
    let moved = tell_bot(&visit, Method::PATCH, kind, &id, &body).await;
    answer(&engine, &visit, request, moved, Then::Stays).await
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
    let changed = written(call_rights::write(
        visit.engine(),
        visit.member.clone(),
        body,
    ));
    let changed = changed.await;
    answer(&engine, &visit, request, changed, Then::Closes).await
}

/// `POST /planning/absences/{item_id}/delete`.
pub async fn remove_absence(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = named(&request, "item_id");
    let removed = written(async {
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
    let changed = written(absences::write_approval(
        visit.engine(),
        Own(visit.member.clone()),
        JsonBody(json!({ "requireApproval": is_on })),
    ));
    let changed = changed.await;
    answer(&engine, &visit, request, changed, Then::Stays).await
}

/// Writes `body` in the task of the address.
async fn change_task(visit: &Visit, request: &Page, body: Value) -> Result<Value, Failure> {
    let id = named(request, "item_id");
    written(async {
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
    let removed = written(async {
        let task = path_with("task_id", &id)?;
        tasks::remove(visit.engine(), visit.member.clone(), task).await
    })
    .await;
    answer(&engine, &visit, request, removed, Then::Closes).await
}

/// `POST /planning/tasks/{item_id}/pins/{list_id}`: the task in a doing list too.
pub async fn add_pin(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (id, list_id) = (named(&request, "item_id"), named(&request, "list_id"));
    let pinned = written(list_pins::pin(&visit, &list_id, TASKS, &id)).await;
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
    let removed = written(list_pins::unpin(&visit, &list_id, &pin_id)).await;
    answer(&engine, &visit, request, removed, Then::Stays).await
}
