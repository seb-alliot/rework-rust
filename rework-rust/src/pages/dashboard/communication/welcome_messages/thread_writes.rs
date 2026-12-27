//! What the tab of the welcome thread sends: the whole of it, saved at once, and the
//! messages and the choices added one by one.
use runique::{
    axum::extract::RawQuery,
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{
    EXAMPLE, Example,
    answer::USUAL_COLOR,
    role_menus, texts,
    thread::{self, PageRow, StepRow, channel_link},
    thread_saving,
    writes::{everything_in, sent_form},
};
use base_web::response::Failure;
use dashboard_frame::visit::{
    member_visit::{OwnVisit, Visit, render_page},
    server_choices,
};
use forms_welcome_messages::{WelcomeThread, free_row};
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
    role_menus: Vec<Choice>,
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

/// The thread, its messages and its menu, as the form of the page sent them.
pub(super) async fn save_thread(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
) -> Result<Value, Failure> {
    thread_saving::check_write(engine, visit).await?;
    let form = sent_form::<WelcomeThread>(request, WelcomeThread::NAME).await?;
    let sent = form
        .read(
            &everything_in(request),
            &channel_link(visit),
            visit.guild_id(),
        )
        .map_err(|why| Failure::refused(StatusCode::BAD_REQUEST, &why))?;
    let transaction = request.db_atomic().await?;
    thread_saving::save(engine, visit, transaction, sent).await?;
    Ok(Value::Null)
}

/// `GET /announcement/thread/steps/new`
pub async fn new_step(
    Extension(engine): Extension<AEngine>,
    RawQuery(query): RawQuery,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let added = NewStep {
        step: thread::new_step(free_row(&query.unwrap_or_default(), "step")),
        example: EXAMPLE,
        role_menus: role_menus::of_server(&engine.db, visit.guild_id()).await?,
        text: kept_texts(texts::TEXTS),
    };
    Ok(render_page(request, STEP, None, "added", &added))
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
