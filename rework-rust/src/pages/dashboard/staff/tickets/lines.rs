//! The lines added one by one to the settings of the tickets: a kind of ticket, a
//! question of its form, a name the staff answers under. They are saved with the form.
use runique::{http::request::Request as Page, prelude::*};

use super::{
    PATH, Rights,
    settings::{self, Kind, Profile, Question, Settings},
    texts,
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{Visit, render_page};
use guild_tickets::formulaires::{
    KINDS, MOST_PROFILES, MOST_QUESTIONS, PROFILES, QUESTIONS, TicketKind, places_in,
};
use tools::{
    forms::htmx_forms::check_token,
    page::page_links::link_to,
    writing::translated_texts::{Texts, texts as translated},
};

const LINE: &str = "pages/dashboard/staff/_ticket_settings_line.html";
/// What the template calls it.
const NAME: &str = "line";

/// What a list of the page sends: its lines, in their order.
type Sent = Query<Vec<(String, String)>>;

/// What `LINE` shows: one of the three.
#[derive(Default, Serialize)]
struct Line<'a> {
    kind: Option<Kind<'a>>,
    question: Option<Question<'a>>,
    profile: Option<Profile<'a>>,
    /// The list of the question.
    list: String,
    settings: Option<Settings<'a>>,
    here: String,
    text: Texts,
}

/// Who manages the settings adds to them.
fn is_closed(visit: &Visit) -> bool {
    !visit.member.access.can_manage_settings()
}

/// The settings, as those who manage them see them.
fn settings_of<'a>(visit: &Visit, answers: &'a settings::Answers) -> Settings<'a> {
    let rights = Rights {
        sees: true,
        deletes: true,
        manages: true,
    };
    answers.shown(visit, &rights, &settings::Asked::default())
}

/// The numbers of the lines of `list`.
fn places(sent: &[(String, String)], list: &str) -> Vec<usize> {
    let lines = sent.iter().filter(|(name, _)| name == list);
    lines.filter_map(|(_, at)| at.parse().ok()).collect()
}

/// The first number left.
fn first_free_number(taken: &[usize]) -> usize {
    (0..).find(|at| !taken.contains(at)).unwrap_or(taken.len())
}

fn drawn(visit: &Visit, request: Page, line: Line) -> Response {
    let line = Line {
        here: link_to(visit.guild_id(), PATH),
        text: translated(texts::TEXTS),
        ..line
    };
    render_page(request, LINE, None, NAME, &line)
}

/// `GET /tickets/config/types/line`: as many as the server wants.
pub async fn new_kind(Query(sent): Sent, visit: Visit, request: Page) -> Result<Response, Failure> {
    if is_closed(&visit) {
        return Ok(StatusCode::FORBIDDEN.into_response());
    }
    let taken = places(&sent, KINDS);
    let category = sent.iter().find(|(name, _)| name == "ticketCategoryId");
    let category = category.map_or("", |(_, id)| id.as_str());
    let Some(answers) = settings::Answers::read(&visit).await else {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    };
    let saved = settings::new_kind(taken.len() + 1, category);
    let line = Line {
        kind: Some(answers.new_kind_at(first_free_number(&taken), &saved)),
        settings: Some(settings_of(&visit, &answers)),
        ..Line::default()
    };
    Ok(drawn(&visit, request, line))
}

/// `POST /tickets/config/types/{at}/copy`: the kind as it is written, saved or not.
pub async fn copy_kind(visit: Visit, request: Page) -> Result<Response, Failure> {
    check_token(&request)?;
    if is_closed(&visit) {
        return Ok(StatusCode::FORBIDDEN.into_response());
    }
    let nothing = StrMap::default();
    let sent = request.prisme.checked_data().unwrap_or(&nothing);
    let taken = places_in(sent, KINDS);
    let at = request.get_path("at").and_then(|at| at.parse().ok());
    let Some(at) = at.filter(|at| taken.contains(at)) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let copy = settings::copy_of(TicketKind::sent_at(sent, at));
    let Some(answers) = settings::Answers::read(&visit).await else {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    };
    let line = Line {
        kind: Some(answers.kind_at(first_free_number(&taken), &copy)),
        settings: Some(settings_of(&visit, &answers)),
        ..Line::default()
    };
    Ok(drawn(&visit, request, line))
}

/// `GET /tickets/config/types/{at}/questions/line`.
pub async fn new_question(
    Query(sent): Sent,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    if is_closed(&visit) {
        return Ok(StatusCode::FORBIDDEN.into_response());
    }
    let at = request
        .get_path("at")
        .and_then(|at| at.parse::<usize>().ok());
    let Some(at) = at else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let list = format!("{KINDS}_{at}_{QUESTIONS}");
    let taken = places(&sent, &list);
    let number = first_free_number(&taken);
    if number >= MOST_QUESTIONS {
        // Full: nothing is added.
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let Some(answers) = settings::Answers::read(&visit).await else {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    };
    let line = Line {
        question: Some(Question::new(number, taken.len() + 1)),
        list,
        settings: Some(settings_of(&visit, &answers)),
        ..Line::default()
    };
    Ok(drawn(&visit, request, line))
}

/// `GET /tickets/config/profiles/line`.
pub async fn new_profile(
    Query(sent): Sent,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    if is_closed(&visit) {
        return Ok(StatusCode::FORBIDDEN.into_response());
    }
    let number = first_free_number(&places(&sent, PROFILES));
    if number >= MOST_PROFILES {
        // Full: nothing is added.
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let line = Line {
        profile: Some(Profile::new(number)),
        ..Line::default()
    };
    Ok(drawn(&visit, request, line))
}
