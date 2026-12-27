//! The messages of the welcome thread and the choices of its menu: rows added one by
//! one, saved together by the bot (`/welcome-thread/steps` and `/welcome-thread/pages`).
use runique::{
    axum::extract::RawQuery,
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{
    EXAMPLE, Example, Tab,
    answer::USUAL_COLOR,
    texts,
    thread::{self, PageRow, StepRow, channel_link},
    writes::{answer, everything_in, sent_form},
};
use base_web::response::Failure;
use dashboard_frame::{
    communication::answers::ask_bot,
    visit::{
        member_visit::{OwnVisit, Visit, render_page},
        server_choices,
    },
};
use forms_welcome_messages::{MenuPages, ThreadSteps, free_row};
use tools::{
    discord::emojis::Emojis,
    forms::form_choices::Choice,
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};

const STEP: &str = "pages/dashboard/communication/_welcome_thread_step.html";
const PAGE: &str = "pages/dashboard/communication/_welcome_thread_page.html";

/// A message added to the thread. `thread_forms.js` says who sends it.
#[derive(Serialize)]
struct NewStep {
    step: StepRow,
    example: Example,
    text: &'static Texts,
}

/// A choice added to the menu.
#[derive(Serialize)]
struct NewPage {
    page: PageRow,
    thread: PageChoices,
    emojis: Emojis,
    text: &'static Texts,
}

#[derive(Serialize)]
struct PageChoices {
    channels: Vec<Choice>,
    roles: Vec<Choice>,
    usual_color: &'static str,
}

/// `POST /announcement/thread/steps/save`
pub async fn save_steps(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let steps = match sent_form::<ThreadSteps>(&request, ThreadSteps::NAME).await {
        Ok(form) => form.body(&everything_in(&request)).map_err(bad_request),
        Err(failure) => Err(failure),
    };
    let written = replace(&visit, "/welcome-thread/steps", steps).await;
    let said = "announcements_thread_sequence_saved_success";
    Box::pin(answer(&engine, &visit, request, Tab::Thread, written, said)).await
}

/// `POST /announcement/thread/pages/save`
pub async fn save_pages(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let pages = match sent_form::<MenuPages>(&request, MenuPages::NAME).await {
        Ok(form) => form
            .body(&everything_in(&request), &channel_link(&visit))
            .map_err(bad_request),
        Err(failure) => Err(failure),
    };
    let written = replace(&visit, "/welcome-thread/pages", pages).await;
    let said = "announcements_thread_pages_saved_success";
    Box::pin(answer(&engine, &visit, request, Tab::Thread, written, said)).await
}

/// `GET /announcement/thread/steps/new`
pub async fn new_step(RawQuery(query): RawQuery, OwnVisit(_): OwnVisit, request: Page) -> Response {
    let added = NewStep {
        step: thread::new_step(free_row(&query.unwrap_or_default(), "step")),
        example: EXAMPLE,
        text: kept_texts(texts::TEXTS),
    };
    render_page(request, STEP, None, "added", &added)
}

/// `GET /announcement/thread/pages/new`
pub async fn new_page(
    RawQuery(query): RawQuery,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Response {
    let (channels, roles) = tokio::join!(
        server_choices::writable_channels(&visit),
        server_choices::roles(&visit),
    );
    let added = NewPage {
        page: thread::new_page(free_row(&query.unwrap_or_default(), "page")),
        thread: PageChoices {
            channels: channels.unwrap_or_default(),
            roles: roles.unwrap_or_default(),
            usual_color: USUAL_COLOR,
        },
        emojis: Emojis::of(visit.guild_id()),
        text: kept_texts(texts::TEXTS),
    };
    render_page(request, PAGE, None, "added", &added)
}

fn bad_request(why: String) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &why)
}

async fn replace(
    visit: &Visit,
    path: &str,
    rows: Result<Value, Failure>,
) -> Result<Value, Failure> {
    ask_bot(visit, Method::PUT, path, &rows?).await
}
