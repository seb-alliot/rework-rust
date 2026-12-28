//! What is written from the staff's page, and from the tab of the staff in the file of
//! a member. The bot does what Discord has to hear of; the rest is written here. Each
//! route checks by itself who may write.
mod chart;
mod discipline;
mod grades_and_poles;
mod polls;
mod staff_members;

use chrono::{DateTime, Utc};
use runique::{
    error,
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    success,
};

use super::{
    Asked, CONTENT, NAME, PATH, Tab, answer::Members, grades_and_poles::roles_forms::Imported,
    page_of,
};
use crate::member_case::OpenedCase;
use base_web::response::Failure;
use dashboard_frame::visit::server_clock::clock_of;
use dashboard_frame::visit::{
    member_visit::{Visit, render_page},
    opened_page::OpenedPage,
};
use guild_staff::team::members;
use tools::{
    answers::route_answers::read_answer,
    forms::htmx_forms::{
        is_from_htmx, leaving_for, moved_to, refused, saying_failed, with_failure_message,
    },
    writing::translated_texts::text,
};

pub use chart::{add_drawn_pole, add_frame, move_grade, move_member, move_pole, write_canvas};
pub use discipline::{
    add_blacklisted, add_warning, change_discipline, change_places, lift_blacklisted,
    remove_warning,
};
pub use grades_and_poles::{
    add_grade, add_level, add_panel, add_pole, apply_separators, change_grade, change_level,
    change_panel, change_pole, import_grade, remove_grade, remove_level, remove_panel, remove_pole,
};
pub use polls::{add_poll, close_poll, vote};
pub use staff_members::{
    add_member, add_member_pole, change_member_levels, change_status, remove_member_pole,
    shift_grade, switch_tutor,
};

/// What a write leaves on the page.
struct Done {
    said: Said,
    then: Then,
    imported: Option<Imported>,
}

enum Said {
    /// The page shows it.
    Nothing,
    Done(String),
    /// A part of it was refused, and why.
    Failed(String),
}

enum Then {
    /// The dialog that the address opened closes.
    Closes,
    /// It stays open.
    Stays,
    /// The page is drawn with this address.
    Asks(String),
}

impl Done {
    fn quietly() -> Self {
        Self {
            said: Said::Nothing,
            then: Then::Closes,
            imported: None,
        }
    }

    fn saying(said: String) -> Self {
        Self {
            said: Said::Done(said),
            ..Self::quietly()
        }
    }

    fn failing(said: String) -> Self {
        Self {
            said: Said::Failed(said),
            ..Self::quietly()
        }
    }

    fn stays(self) -> Self {
        Self {
            then: Then::Stays,
            ..self
        }
    }
}

fn failure_text(failure: &Failure) -> String {
    let said = match failure {
        Failure::Refused(_, said) => said.get("error").and_then(Value::as_str),
        _ => None,
    };
    said.map_or_else(|| text("save_failed"), str::to_owned)
}

fn words<'a>(body: &'a Map<String, Value>, name: &str) -> &'a str {
    body.get(name).and_then(Value::as_str).unwrap_or_default()
}

/// How the page names a member of the staff.
async fn name_of(visit: &Visit, user_id: &str) -> String {
    let staff = read_answer::<Members>(members::read(visit.engine(), visit.member.clone())).await;
    let members = staff.map(|answer| answer.members).unwrap_or_default();
    let member = members.iter().find(|member| member.user_id == user_id);
    member.map_or_else(|| user_id.to_owned(), |member| member.name())
}

fn instant(at: DateTime<Utc>) -> Value {
    json!(at.to_rfc3339())
}

/// The page as it is after what was done, or why it wasn't.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    done: Result<Done, Failure>,
) -> Result<Response, Failure> {
    let case = OpenedCase::of(visit, &request);
    let opened = OpenedPage::of(visit, &request, PATH);
    let done = match done {
        Ok(done) => done,
        Err(failure) => {
            let back = case.map_or_else(|| opened.address(), |case| case.address());
            return Ok(refused(&request, failure, &back).await);
        }
    };
    let part = if let Some(case) = case {
        if is_from_htmx(&request.headers) {
            case.drawn(engine, visit, request).await?
        } else {
            return Ok(opened_again(&request, &case.address(), done.said).await);
        }
    } else {
        let mut asked: Asked = opened.asked();
        let query = match done.then {
            Then::Stays => None,
            Then::Closes => Some(asked.filters()),
            Then::Asks(query) => Some(query),
        };
        let opened = match &query {
            Some(query) => opened.asking(query.trim_start_matches('?')),
            None => opened,
        };
        let address = opened.address();
        if !is_from_htmx(&request.headers) {
            return Ok(opened_again(&request, &address, done.said).await);
        }
        asked = opened.asked();
        asked.imported = done.imported;
        let tab = Tab::named(&opened.tab).unwrap_or(Tab::Members);
        let Some((_, page)) = page_of(engine, visit, tab, &asked, &request.headers).await? else {
            return Ok(StatusCode::NOT_FOUND.into_response());
        };
        moved_to(render_page(request, CONTENT, None, NAME, &page), &address)
    };
    Ok(match done.said {
        Said::Nothing => part,
        Said::Done(said) => with_failure_message(part, &said),
        Said::Failed(said) => saying_failed(part, &said),
    })
}

/// Sent without htmx: the page that opens says it.
async fn opened_again(request: &Page, address: &str, said: Said) -> Response {
    match said {
        Said::Nothing => {}
        Said::Done(said) => {
            success!(request.notices => said);
        }
        Said::Failed(said) => {
            error!(request.notices => said);
        }
    }
    leaving_for(request, address)
}

/// The same for what the page already shows: it stays as it is.
async fn answer_nothing(visit: &Visit, request: &Page, done: Result<(), Failure>) -> Response {
    let address = OpenedPage::of(visit, request, PATH).address();
    match done {
        Ok(()) if is_from_htmx(&request.headers) => StatusCode::NO_CONTENT.into_response(),
        Ok(()) => leaving_for(request, &address),
        Err(failure) => refused(request, failure, &address).await,
    }
}
