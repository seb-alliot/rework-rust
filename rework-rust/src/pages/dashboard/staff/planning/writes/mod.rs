//! What the planning changes. The bot plans the meetings, the calls, the absences and
//! the new tasks, which it tells Discord; the rest is written here. Each route checks by
//! itself who may write.
mod absences;
mod calls;
mod meetings;
mod reminders;
mod tasks;
mod team_times;

use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{CONTENT, NAME, PATH, Shown, read_browser_address, show};
use base_bot::relay::Refusal;
use base_web::response::Failure;
use dashboard_frame::visit::server_clock::clock_of;
use dashboard_frame::{
    staff::answers::{from_bot, sent_form_and_values},
    visit::member_visit::{OwnVisit, Visit, render_page},
};
use forms_planning::{ItemFields, ItemMove, NewServerEvent};
use tools::{
    forms::htmx_forms::{
        check_action, is_from_htmx, leaving_for, moved_to, refused, saved_form, saying_failed,
        why_refused,
    },
    page::page_links::link_to,
    writing::translated_texts::text_with,
};

pub use absences::{add_absence, change_approval, remove_absence, set_absence_status};
pub use calls::{add_call, change_call_rights, move_call, remove_call, rename_call};
pub use meetings::{
    add_meeting, answer_meeting, change_meeting, excuse_from_meeting, move_meeting, remove_meeting,
    rename_meeting, set_meeting_status,
};
pub use reminders::{add_pin, add_reminder, add_reminder_about, remove_pin, remove_reminder};
pub use tasks::{
    add_task, change_task_field, move_task, remove_task, set_task_length, set_task_status,
    undate_task,
};
pub use team_times::{
    add_date_poll, close_date_poll, remove_date_poll, save_availability, team_availability,
    vote_on_date,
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
use sent;

fn planning_of(visit: &Visit) -> String {
    link_to(visit.guild_id(), PATH)
}

/// What the address calls `name`.
fn named(request: &Page, name: &str) -> String {
    request.get_path(name).unwrap_or_default().to_owned()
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
        Ok(_) => Ok(saved_form(
            show_page_again(engine, visit, request, then).await?,
        )),
        Err(failure) => Ok(refused(&request, failure, &planning_of(visit)).await),
    }
}

async fn show_page_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    then: Then,
) -> Result<Response, Failure> {
    let asked = read_browser_address(&request.headers);
    let closes = then == Then::Closes && asked.opens();
    let asked = if closes { asked.closed() } else { asked };
    let headers = request.headers.clone();
    let shown = show(engine, visit, &asked, &headers, |_, shown| {
        let page = match shown {
            Shown::Page(page) => page,
            Shown::Bubble(_) => return leaving_for(&request, &planning_of(visit)),
        };
        // Sent without htmx, or the planning can't be drawn any more.
        if !is_from_htmx(&request.headers) || page.content.is_none() {
            return leaving_for(&request, &page.here);
        }
        let part = render_page(request, CONTENT, None, NAME, page);
        if closes {
            moved_to(part, &page.here)
        } else {
            part
        }
    });
    let shown = shown.await?;
    Ok(shown.unwrap_or_else(|| StatusCode::NOT_FOUND.into_response()))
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
        let part = show_page_again(engine, visit, request, Then::Closes).await?;
        return Ok(saying_failed(part, &said));
    }
    answer(engine, visit, request, Ok(Value::Null), Then::Closes).await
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

async fn rename_by_bot(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
    kind: &str,
) -> Result<Response, Failure> {
    let renamed = async {
        let (_, sent) = sent_form_and_values::<ItemFields>(&request).await?;
        let body = json!({ "title": sent.get("title") });
        tell_bot(
            &visit,
            Method::PATCH,
            kind,
            &named(&request, "item_id"),
            &body,
        )
        .await
    }
    .await;
    answer(&engine, &visit, request, renamed, Then::Stays).await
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
