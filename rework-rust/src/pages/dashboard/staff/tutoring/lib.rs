//! `/dashboard/{guild_id}/tutoring`: the tutorings of the staff, as
//! `Tutoring.svelte` shows them: the home, `/tutoring/programs` for the path and
//! the rhythm, and `/tutoring/{id}` for one tutoring.
mod answer;
mod choices;
mod home;
mod period;
mod programs;
mod routes;
mod texts;
mod tutoring_card;
mod writes;

use runique::{http::request::Request as Page, prelude::*};

use self::{
    answer::{Candidates, Overview, PeriodAnswer},
    home::Home,
    period::PeriodView,
    programs::{Programs, ProgramsRead},
};
use base_web::response::Failure;
use choices::{Choice, Targets};
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    visit::member_visit::{Visit, render_page},
};
use tools::{
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::translated_texts::{Texts, texts},
};
use tutoring_card::{Badge, Card, day_of, mentor_text, status_badge};

pub use routes::routes;
pub use writes::{
    add_log, add_mission, add_report, change_details, change_rhythm, create, decide,
    note_objective, open_missions, remove, remove_objective, save_objective,
};

const TEMPLATE: &str = "pages/dashboard/staff/tutoring.html";

/// What the buttons and the forms change, for htmx.
const PART: &str = "pages/dashboard/staff/_tutoring_content.html";

/// What the templates call the page.
const NAME: &str = "tutoring";

const PATH: &str = "/tutoring";

const MODULE: &str = "tutoring";

/// The view of the path and the rhythm; the others are named by a tutoring.
const PROGRAMS: &str = "programs";

/// What the address asks of the view: the modal it opens with.
#[derive(Default, Deserialize)]
pub struct Asked {
    /// `programs`: the objective edited, `new` for a new one.
    item: Option<String>,
    /// `programs`: the step of the new objective.
    step: Option<String>,
}

/// What `pages/dashboard/staff/_tutoring_content.html` shows.
#[derive(Serialize)]
struct TutoringPage<'a> {
    is_off: bool,
    module: PageModule,
    /// `home`, `programs` or `period`.
    view: &'static str,
    /// One of them, the view's; `None` when the bot doesn't answer.
    home: Option<Home<'a>>,
    programs: Option<Programs<'a>>,
    period: Option<PeriodView<'a>>,
    /// The home, where « back » leads.
    back: String,
    text: Texts,
}

pub async fn tutoring(
    Extension(engine): Extension<AEngine>,
    Query(asked): Query<Asked>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let view = request.get_path("view").unwrap_or_default().to_string();
    show(&engine, &visit, request, &view, &asked).await
}

/// The view called `name`, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    name: &str,
    asked: &Asked,
) -> Result<Response, Failure> {
    let (shell, zone, read) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
        Read::ask(visit, name, asked),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let view = match name {
        "" => "home",
        PROGRAMS => "programs",
        _ => "period",
    };
    let mut page = TutoringPage {
        is_off,
        module: PageModule::of(&state, id, MODULE, PATH),
        view,
        home: None,
        programs: None,
        period: None,
        back: link_to(id, PATH),
        text: texts(texts::TEXTS),
    };
    if !is_off {
        match &read {
            Read::Home(read) => {
                page.home = read
                    .as_deref()
                    .map(|(overview, candidates)| home::shown(visit, overview, candidates, &zone));
            }
            Read::Programs(read) => {
                page.programs = read.as_deref().map(|read| programs::shown(id, read, asked));
            }
            Read::Period(read) => {
                page.period = Some(period::shown(visit, read.as_deref(), &zone));
            }
        }
    }
    Ok(if is_from_htmx(&request.headers) {
        render_page(request, PART, None, NAME, &page)
    } else {
        render_page(request, TEMPLATE, Some(&shell), NAME, &page)
    })
}

/// What the bot answers for a view; `None` when it doesn't.
enum Read {
    Home(Option<Box<(Overview, Candidates)>>),
    Programs(Option<Box<ProgramsRead>>),
    Period(Option<Box<(PeriodAnswer, Option<Candidates>)>>),
}

impl Read {
    async fn ask(visit: &Visit, name: &str, asked: &Asked) -> Self {
        match name {
            "" => Self::Home(home::read(visit).await.map(Box::new)),
            PROGRAMS => {
                let opens_editor = asked.item.is_some();
                Self::Programs(programs::read(visit, opens_editor).await.map(Box::new))
            }
            _ => Self::Period(
                period::read_with_candidates(visit, name)
                    .await
                    .map(Box::new),
            ),
        }
    }
}
