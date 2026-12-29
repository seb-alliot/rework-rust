//! `/dashboard/{guild_id}/daily-questions`: the series of questions the bot posts at a
//! fixed interval. A series (`?new=1`, `?edit=`) and a question (`?ask=`, with its
//! series) are written in a window, which htmx asks for.
mod bot_answers;
mod routes;
mod series_cards;
mod window;
mod writes;

use runique::{http::request::Request as Page, prelude::*};

use base_web::response::Failure;
use bot_answers::{Answer, Series};
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    visit::member_visit::{Visit, render_page},
};
use series_cards::SeriesCard;
use tools::{
    answers::route_answers::read_answer,
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};
use window::Asked;

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/community/daily_questions.html";

/// What the windows and the buttons change, for htmx.
const PART: &str = "pages/dashboard/community/_daily_questions_content.html";

const PATH: &str = "/daily-questions";

/// They run with the events.
const MODULE: &str = "events";

const TEXTS: &[&str] = &[
    "common_error_occurred",
    "nav_daily_questions",
    "qotd_add_question",
    "qotd_approve",
    "qotd_delete_question",
    "qotd_delete_series",
    "qotd_description",
    "qotd_edit_series",
    "qotd_empty_hint",
    "qotd_empty_title",
    "qotd_new_series",
    "qotd_no_question",
    "qotd_paused",
];

/// What `pages/dashboard/community/daily_questions.html` shows, and its part.
#[derive(Serialize)]
struct DailyQuestionsPage {
    is_off: bool,
    module: PageModule,
    may_manage: bool,
    address: String,
    /// `None` when they can't be read.
    series: Option<Vec<SeriesCard>>,
    text: &'static Texts,
}

pub async fn daily_questions(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    match Asked::of(&request).filter(|_| is_from_htmx(&request.headers)) {
        Some(asked) => asked.show(&engine, &visit, request).await,
        None => show(&engine, &visit, request).await,
    }
}

async fn all_series(visit: &Visit) -> Option<Vec<Series>> {
    let read = guild_daily_questions::read(visit.engine(), visit.member.clone());
    let answer = read_answer::<Answer>(read).await;
    answer.map(|answer| answer.series)
}

/// The series `id` of the server.
async fn series_named(visit: &Visit, id: &str) -> Result<Series, Failure> {
    let known = all_series(visit).await;
    known
        .into_iter()
        .flatten()
        .find(|series| series.id == id)
        .ok_or_else(|| Failure::refused(StatusCode::NOT_FOUND, &text("common_error_occurred")))
}

/// The page, or its part for htmx.
async fn show(engine: &AEngine, visit: &Visit, request: Page) -> Result<Response, Failure> {
    let (shell, series, zone) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        all_series(visit),
        visit.timezone(engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let cards = |series: Vec<Series>| {
        let cards = series
            .into_iter()
            .map(|series| SeriesCard::of(series, &zone));
        cards.collect()
    };
    let page = DailyQuestionsPage {
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, PATH),
        may_manage: visit.member.access.can_manage_settings() || state.may_configure(MODULE),
        address: link_to(id, PATH),
        series: series.map(cards),
        text: kept_texts(TEXTS),
    };
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "daily_questions",
        &page,
    ))
}
