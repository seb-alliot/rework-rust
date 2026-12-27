//! `/dashboard/{guild_id}/recruitment`: the candidatures to the staff, as
//! `Recruitment.svelte` shows them, and under `?tab=google-forms` the forms of
//! Google they come from. The filters, the search and the open candidature are
//! in the address: the page's parts are read again in place.
mod candidate_file;
mod candidates;
pub mod export;
mod google_forms;
mod routes;
mod saved;
mod settings;
mod texts;
mod writes;

pub use routes::routes;
pub use writes::*;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use self::{
    candidate_file::Reviewing,
    candidates::{Board, FORMS_TAB, View},
    google_forms::{GoogleForms, MadeKey},
    saved::{
        Candidate, CandidaturesAnswer, Forms, FormsAnswer, HierarchiesAnswer, Hierarchy, Tutor,
        TutorsAnswer,
    },
    settings::Settings,
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    visit::member_visit::{Visit, render_page},
};
use guild_custom_forms as custom_forms;
use guild_recruitment::{candidatures, eligible_tutors};
use guild_recruitment_forms as recruitment_forms;
use guild_staff::organisation::poles;
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::measures::PageTab,
    forms::htmx_forms::is_from_htmx,
    page::page_links::{link_to, query_of},
    writing::translated_texts::{Texts, text, text_with, texts},
};

const TEMPLATE: &str = "pages/dashboard/staff/recruitment.html";
/// The page without the frame around it.
const CONTENT: &str = "pages/dashboard/staff/_recruitment_content.html";
/// What the templates call the page.
const NAME: &str = "recruitment";
const PATH: &str = "/recruitment";
const MODULE: &str = "recruitment";

#[derive(Default, Deserialize)]
pub struct Asked {
    tab: Option<String>,
    status: Option<String>,
    q: Option<String>,
    form: Option<String>,
    sort: Option<String>,
    id: Option<String>,
    then: Option<String>,
}

/// What `pages/dashboard/staff/_recruitment_content.html` shows.
#[derive(Serialize)]
struct RecruitmentPage<'a> {
    is_off: bool,
    module: PageModule,
    may_configure: bool,
    tabs: Vec<PageTab>,
    shows_forms: bool,
    /// On the tab of the candidatures; `None` when the bot doesn't give them.
    board: Option<Board<'a>>,
    /// On the other tab; `None` when the bot doesn't give them.
    google_forms: Option<GoogleForms>,
    /// The page's own address, under which it is written.
    here: &'a str,
    /// The key just made, shown this once.
    key: Option<MadeKey>,
    /// Where a form of recruitment is made.
    forms_page: String,
    settings: Option<Settings>,
    /// `Formulaire : {name}`, for the script to fill.
    script_of: String,
    /// `Enregistre ({mod}+S)`, the key being the one of the member's computer.
    save_step: String,
    text: Texts,
}

/// What the bot knows of the candidatures.
struct Known {
    candidatures: Option<Vec<Candidate>>,
    forms: Forms,
    google_forms: Option<FormsAnswer>,
    tutors: Vec<Tutor>,
    hierarchies: Vec<Hierarchy>,
}

impl Known {
    /// With `only_forms`, the tab of the forms: nothing else is asked.
    async fn ask(visit: &Visit, only_forms: bool) -> Self {
        if only_forms {
            return Self {
                candidatures: None,
                forms: Forms::default(),
                google_forms: read_answer(recruitment_forms::read(
                    visit.engine(),
                    visit.member.clone(),
                ))
                .await,
                tutors: Vec::new(),
                hierarchies: Vec::new(),
            };
        }
        let ((candidatures, forms), tutors, hierarchies) = tokio::join!(
            candidatures_and_forms(visit, false),
            read_answer::<TutorsAnswer>(eligible_tutors::read(
                visit.engine(),
                visit.member.clone()
            )),
            read_answer::<HierarchiesAnswer>(poles::read(visit.engine(), visit.member.clone())),
        );
        Self {
            candidatures,
            forms,
            google_forms: None,
            tutors: tutors.map(|answer| answer.tutors).unwrap_or_default(),
            hierarchies: hierarchies
                .map(|answer| answer.hierarchies)
                .unwrap_or_default(),
        }
    }
}

/// The candidatures, `None` when the bot doesn't give them, and the forms they
/// answer: a form that can't be read leaves its ids as they are. `keeps_sent`: with
/// the candidatures as the bot gives them.
async fn candidatures_and_forms(
    visit: &Visit,
    keeps_sent: bool,
) -> (Option<Vec<Candidate>>, Forms) {
    let (candidatures, own, custom) = tokio::join!(
        read_answer::<CandidaturesAnswer>(candidatures::read(visit.engine(), visit.member.clone())),
        read_answer::<FormsAnswer>(recruitment_forms::read(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer::<FormsAnswer>(async {
            custom_forms::read(
                visit.engine(),
                visit.member.clone(),
                query_in("/custom-forms?includeStructure=true")?,
            )
            .await
        }),
    );
    (
        candidatures.map(|answer| answer.read(keeps_sent)),
        Forms::read([own, custom]),
    )
}

pub async fn recruitment(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, asked, None).await
}

/// The page as `asked`, or its content for htmx. `key`: the one just made.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: Asked,
    key: Option<MadeKey>,
) -> Result<Response, Failure> {
    let view = View::of(asked);
    let manages = visit.member.access.can_manage_settings();
    let (shell, known, zone, settings) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        Known::ask(visit, view.shows_forms),
        visit.timezone(engine),
        async {
            if !manages {
                return None;
            }
            Some(Settings::ask(visit).await)
        },
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let may_configure = manages || state.may_configure(MODULE);
    let here = link_to(id, PATH);
    let Known {
        candidatures,
        forms,
        google_forms,
        tutors,
        hierarchies,
    } = known;
    let reviewing = Reviewing {
        here: &here,
        may_moderate: manages || state.may_moderate(MODULE),
        tutors,
        hierarchies,
    };
    let board = candidatures
        .as_ref()
        .map(|all| Board::of(all, &forms, &view, &zone, reviewing));
    let settings = match settings {
        // The right of a member who doesn't manage the server is in its state.
        None if may_configure => Some(Settings::ask(visit).await?),
        settings => settings.transpose()?,
    };
    let tab = |label: &str, icon, tab: &str| PageTab {
        label: text(label),
        icon,
        href: format!("{here}{}", query_of(&[("tab", tab)])),
        active: view.shows_forms != tab.is_empty(),
    };
    let page = RecruitmentPage {
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, PATH),
        may_configure,
        tabs: vec![
            tab("recruit_tab_applications", "users", ""),
            tab("recruit_tab_google_forms", "file-text", FORMS_TAB),
        ],
        shows_forms: view.shows_forms,
        board,
        google_forms: google_forms.map(|answer| GoogleForms::of(answer, id, &here)),
        here: &here,
        key,
        forms_page: link_to(id, "/forms"),
        settings,
        script_of: text_with("recruit_script_modal_form", &[("name", "{name}")]),
        save_step: text_with("recruit_script_step5", &[("mod", "{mod}")]),
        text: texts(texts::TEXTS),
    };
    Ok(if is_from_htmx(&request.headers) {
        render_page(request, CONTENT, None, NAME, &page)
    } else {
        render_page(request, TEMPLATE, Some(&shell), NAME, &page)
    })
}
