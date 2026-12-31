//! What htmx asks one at a time: a line to write in a list of the cell, saved with
//! its form, and a case of the network, whose opening is written down.
use runique::{http::request::Request as Page, prelude::*};

use super::{
    customization::{Block, Line, blank_task},
    resources::LANGUAGES,
};
use crate::{
    PATH,
    cases::network_cases::EntrustedFile,
    saved::{EntrustedAnswer, PlanTask, Resource, Status, TaskPlan},
    texts,
};
use base_web::response::Failure;
use dashboard_frame::{
    staff::answers::{from_bot, named},
    visit::member_visit::{Visit, render_page},
};
use form_shared::page_form::line_start;
use guild_wellbeing::{self as wellbeing, formulaires::MOST_PLAN_TASKS};
use tools::{
    answers::route_answers::{path_with, read_answer, read_answer_or_why},
    page::page_links::link_to,
    writing::translated_texts::{Texts, texts as translated},
};

const LINE: &str = "pages/dashboard/staff/_wellbeing_line.html";
const ENTRUSTED: &str = "pages/dashboard/staff/_wellbeing_entrusted.html";

/// What a list of the page sends: the numbers of its lines, under its name.
type Sent = Query<Vec<(String, String)>>;

/// What `LINE` shows: one of the three.
#[derive(Default, Serialize)]
struct Added {
    word: Option<Line>,
    task: Option<PlanTask>,
    /// What the names of the fields of the task start with.
    start: String,
    resource: Option<Resource>,
    at: usize,
    languages: [&'static str; 6],
    /// The tasks a plan may have.
    most_tasks: usize,
    here: String,
    text: Texts,
}

/// What `ENTRUSTED` shows.
#[derive(Serialize)]
struct Entrusted {
    case: EntrustedFile,
    here: String,
    text: Texts,
}

/// The first number `list` has left.
fn first_free_number(sent: &[(String, String)], list: &str) -> usize {
    let taken: Vec<usize> = sent
        .iter()
        .filter(|(name, _)| name == list)
        .filter_map(|(_, at)| at.parse().ok())
        .collect();
    (0..).find(|at| !taken.contains(at)).unwrap_or(taken.len())
}

fn drawn(visit: &Visit, request: Page, added: Added) -> Response {
    let added = Added {
        most_tasks: MOST_PLAN_TASKS,
        here: link_to(visit.guild_id(), PATH),
        text: translated(texts::TEXTS),
        ..added
    };
    render_page(request, LINE, None, "line", &added)
}

/// `GET /wellbeing/resources/line`.
pub async fn new_resource(Query(sent): Sent, visit: Visit, request: Page) -> Response {
    let added = Added {
        resource: Some(Resource::default()),
        at: first_free_number(&sent, "resources"),
        languages: LANGUAGES,
        ..Added::default()
    };
    drawn(&visit, request, added)
}

/// `GET /wellbeing/custom/{block}/line`.
pub async fn new_word(Query(sent): Sent, visit: Visit, request: Page) -> Response {
    let Some(block) = Block::named(&named(&request, "block")) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let plans = if block == Block::Categories {
        plans_of(&visit).await
    } else {
        Vec::new()
    };
    let added = Added {
        word: Some(Line::blank(
            block,
            first_free_number(&sent, block.name()),
            plans,
        )),
        ..Added::default()
    };
    drawn(&visit, request, added)
}

/// The plans of tasks as they were last saved.
async fn plans_of(visit: &Visit) -> Vec<TaskPlan> {
    let status = read_answer::<Status>(wellbeing::status::read(
        visit.engine(),
        visit.member.clone(),
    ));
    let custom = status.await.and_then(|status| status.customization);
    custom.map_or_else(Vec::new, |custom| custom.task_plans)
}

/// `GET /wellbeing/custom/plans/{at}/line`: a task of the plan `at`.
pub async fn new_plan_task(Query(sent): Sent, visit: Visit, request: Page) -> Response {
    let Some(plan) = request.get_path("at").and_then(|at| at.parse().ok()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let plan = line_start("", Block::TaskPlans.name(), plan);
    let at = first_free_number(&sent, &format!("{plan}tasks"));
    let added = Added {
        task: Some(blank_task()),
        start: format!("{plan}tasks"),
        at,
        ..Added::default()
    };
    drawn(&visit, request, added)
}

/// `GET /wellbeing/network/{case_id}`: read by its referent, which the cell it
/// comes from finds in its journal.
pub async fn entrusted_case(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let id = named(&request, "case_id");
    let read = async {
        let case = path_with("case_id", &id)?;
        wellbeing::cases::network::network_cases::read_one(
            visit.engine(),
            visit.member.clone(),
            case,
        )
        .await
    };
    let answer = read_answer_or_why::<EntrustedAnswer>(read);
    let (zone, answer) = tokio::join!(visit.timezone(&engine), answer);
    let part = Entrusted {
        case: EntrustedFile::of(answer.map_err(from_bot)?.item, &zone?),
        here: link_to(visit.guild_id(), PATH),
        text: translated(texts::TEXTS),
    };
    Ok(render_page(request, ENTRUSTED, None, "part", &part))
}
