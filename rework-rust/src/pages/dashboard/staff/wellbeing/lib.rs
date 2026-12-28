//! `/dashboard/{guild_id}/wellbeing`: the follow-up cell, whose confidential
//! cases only its members read, and the direction under an emergency access
//! that is written down.
mod case_part;
mod cases;
mod cell_answers;
mod cell_door;
mod cell_home;
mod cell_review;
mod confidential_lists;
mod emergency;
mod people;
mod person_part;
mod review_part;
mod routes;
mod saved;
mod setup;
mod tabs;
mod texts;
mod writes;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use base_web::response::Failure;
use case_part::opened_case;
use cases::case_board::Board;
use cell_answers::read_answers;
use cell_home::{Cell, Known, mentioned};
use confidential_lists::{list, show_bin, show_signals};
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    people::shown_members::MemberFiles,
    visit::member_visit::{Visit, render_page},
};
use guild_wellbeing as wellbeing;
use person_part::person_file;
use review_part::review;
use saved::Status;
use tools::{
    answers::route_answers::read_answer_or_why,
    writing::translated_texts::{Texts, texts},
};
use writes::*;

pub use routes::routes;
pub use setup::lines::{entrusted_case, new_plan_task, new_resource, new_word};

const TEMPLATE: &str = "pages/dashboard/staff/wellbeing.html";

/// What a write draws again, for htmx.
const CONTENT: &str = "pages/dashboard/staff/_wellbeing_content.html";

const CASE: &str = "pages/dashboard/staff/wellbeing_case.html";

/// The copy of a case, in the window it is printed from.
const PRINTED_COPY: &str = "pages/dashboard/staff/wellbeing_printed_copy.html";

const PROFILE: &str = "pages/dashboard/staff/wellbeing_profile.html";

const LIST: &str = "pages/dashboard/staff/wellbeing_list.html";

const SIGNALS: &str = "pages/dashboard/staff/wellbeing_signals.html";

const BIN: &str = "pages/dashboard/staff/wellbeing_bin.html";

const REVIEW: &str = "pages/dashboard/staff/wellbeing_review.html";

const PATH: &str = "/wellbeing";

const MODULE: &str = "wellbeing";

/// What the templates call the page, and a part of it.
const NAME: &str = "wellbeing";

const PART: &str = "part";

/// The bot's refusal of a session opened too long ago to read the cases.
const SIGN_IN_AGAIN: &str = "WELLBEING_REAUTH";

#[derive(Default, Deserialize)]
pub struct Asked {
    /// A case to open on arrival.
    case: Option<String>,
    /// Someone whose file to open on arrival.
    profile: Option<String>,
    /// The tab to arrive on.
    tab: Option<String>,
    /// A part of the page, for its script: `case` with `open`, `profile` with
    /// `subject`, `bin`, `review`, `list` or `signals`.
    part: Option<String>,
    /// The case the script opens.
    open: Option<String>,
    /// The member whose file of notes the script opens.
    subject: Option<String>,
}

/// What `pages/dashboard/staff/wellbeing.html` shows.
#[derive(Serialize)]
struct WellbeingPage<'a> {
    is_off: bool,
    module: PageModule,
    /// The bot didn't say where the cell stands.
    has_failed: bool,
    /// `None` too for who the bot keeps out of it.
    cell: Option<Cell<'a>>,
    text: Texts,
}

pub async fn wellbeing(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = asked.map_or_else(|_| Asked::default(), |Query(asked)| asked);
    let part = asked.part.as_deref();
    match (part, asked.open.as_deref(), asked.subject.as_deref()) {
        (Some("case"), Some(id), _) => return opened_case(&engine, &visit, request, id).await,
        (Some("bin"), ..) => return show_bin(&engine, &visit, request).await,
        (Some("review"), ..) => return review(&visit, request).await,
        (Some("list"), ..) => return list(&engine, &visit, request).await,
        (Some("signals"), ..) => return show_signals(&engine, &visit, request).await,
        (Some("profile"), _, Some(subject)) => {
            return person_file(&engine, &visit, request, subject).await;
        }
        _ => {}
    }
    show(&engine, &visit, request, &asked).await
}

/// The page, or its content alone for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
) -> Result<Response, Failure> {
    let (shell, zone, status) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        visit.timezone(engine),
        read_answer_or_why::<Status>(wellbeing::status::read(
            visit.engine(),
            visit.member.clone()
        )),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let is_off = state.is_off(MODULE);
    let has_failed = !is_off
        && status
            .as_ref()
            .is_err_and(|refusal| refusal.status != StatusCode::FORBIDDEN);
    let status = status.ok().filter(|_| !is_off);
    let answers = match &status {
        Some(status) => Some(read_answers(visit, status).await),
        None => None,
    };
    let named = match &answers {
        Some(answers) => named_members::members(visit, &mentioned(answers)).await,
        None => HashMap::new(),
    };
    let files = MemberFiles::of(visit, &state);
    let cell = status
        .as_ref()
        .zip(answers.as_ref())
        .map(|(status, answers)| {
            let known = Known {
                status,
                answers,
                named: &named,
                files: &files,
                zone: &zone,
                viewer: visit.member.session.user_id.as_str(),
            };
            Cell::of(visit.guild_id(), &known, asked)
        });
    let page = WellbeingPage {
        is_off,
        module: PageModule::of(&state, visit.guild_id(), MODULE, PATH),
        has_failed,
        cell,
        text: texts(texts::TEXTS),
    };
    let template = if shell.is_some() { TEMPLATE } else { CONTENT };
    Ok(render_page(request, template, shell.as_ref(), NAME, &page))
}
