//! `/dashboard/{guild_id}/events/edit/{event_id}`: preparing an event before it
//! is published on Discord: its texts, where and when it happens, and the
//! questions of a quiz or the challenges of a CTF (`rows`). The rest is saved
//! by the routes of the events, which bring Discord up to date and publish.
mod answer;
mod edition;
mod questions_import;
mod routes;
mod rows;
mod sections;
mod texts;

use runique::{http::request::Request as Page, prelude::*};

use answer::{Answer, Event};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    communication::answers::failure_text,
    community::bot_deeds::done_by,
    layout::{page_frame, page_module::PageModule},
    visit::member_visit::{Visit, render_page},
};
use edition::{Edition, Questions, named, with_choices};
use guild_events::{
    self as events,
    formulaires::{EventSettings, MESSAGES, QuestionsFile},
};
use rows::{ChallengeRow, QuestionRow};
use tools::writing::clock::Clock;
use tools::{
    answers::route_answers::{path_with, read_answer},
    forms::htmx_forms::{is_from_htmx, leaving_for, saved_form},
    page::{event_address::event_in, page_links::link_to},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

pub use questions_import::import_questions;
pub use routes::routes;
pub use rows::{
    delete_challenge, delete_question, new_challenge, new_option, new_question, save_challenge,
    save_question,
};

const TEMPLATE: &str = "pages/dashboard/moderation/event_editor.html";

/// The settings alone, for htmx.
const SETTINGS: &str = "pages/dashboard/moderation/_event_editor_settings.html";

/// Its place in the menu: the page of the events.
const PATH: &str = "/events";
const MODULE: &str = "events";

/// What `pages/dashboard/moderation/event_editor.html` shows.
#[derive(Serialize)]
struct EditorPage {
    is_off: bool,
    module: PageModule,
    title: String,
    description: String,
    back: String,
    /// `None` when the bot doesn't answer, or doesn't know the event.
    event: Option<Edition>,
    /// Those of a quiz and of a CTF.
    questions: Option<Questions>,
    challenges: Vec<ChallengeRow>,
    text: &'static Texts,
}

pub async fn event_editor(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(event_id) = event_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let event = read(&visit, &event_id).await;
    show(&engine, &visit, request, event, None).await
}

/// `POST /events/edit/{event_id}`
pub async fn save_event(
    engine: Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    save(engine, visit, request, false).await
}

/// `POST /events/edit/{event_id}/publish`: saved first, then published.
pub async fn publish_event(
    engine: Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    save(engine, visit, request, true).await
}

async fn save(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
    is_published: bool,
) -> Result<Response, Failure> {
    let Some(event_id) = event_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let Some(event) = read(&visit, &event_id).await else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let config = event.config();
    let form = with_choices(&request, &visit, &event).await;
    let mut form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return show(&engine, &visit, request, Some(event), Some(form)).await,
    };
    let zone = visit.timezone(&engine).await?;
    let sent = request.prisme.checked_data();
    let messages = sent.and_then(|sent| sent.get(MESSAGES)).cloned();
    let body = form.body(
        &event.edited(&config),
        &messages.unwrap_or_default(),
        |written_in, at| {
            let clock = Clock {
                zone,
                now: Utc::now(),
            };
            clock.elsewhere(Some(written_in)).instant(at)
        },
    );
    if let Err(failure) = write(&visit, &event_id, body, is_published).await {
        let why = failure_text(failure).await;
        form.forms_mut().errors.push(why);
        return show(&engine, &visit, request, Some(event), Some(form)).await;
    }
    if is_published {
        success!(request.notices => text("eve_published_toast"));
        let after = event.after_publishing(visit.guild_id());
        return Ok(leaving_for(&request, &after));
    }
    if is_from_htmx(&request.headers) {
        let event = read(&visit, &event_id).await;
        let part = show(&engine, &visit, request, event, None).await?;
        return Ok(saved_form(part));
    }
    success!(request.notices => text("eve_saved_toast"));
    Ok(Redirect::to(&address_of(visit.guild_id(), &event_id)).into_response())
}

/// Saves the event, then publishes it when `is_published`.
async fn write(
    visit: &Visit,
    event_id: &str,
    body: serde_json::Value,
    is_published: bool,
) -> Result<(), Failure> {
    let path = path_with("event_id", event_id)?;
    let member = visit.member.clone();
    done_by(events::changes::save(
        visit.engine(),
        member,
        path,
        JsonBody(body),
    ))
    .await?;
    if is_published {
        let path = path_with("event_id", event_id)?;
        let member = visit.member.clone();
        done_by(events::publication::publish(visit.engine(), member, path)).await?;
    }
    Ok(())
}

fn address_of(guild_id: &str, event_id: &str) -> String {
    link_to(guild_id, &format!("{PATH}/edit/{event_id}"))
}

async fn read(visit: &Visit, event_id: &str) -> Option<Event> {
    let answer = read_answer::<Answer>(async {
        let path = path_with("event_id", event_id)?;
        events::reading::read_one(visit.engine(), visit.member.clone(), path).await
    });
    answer.await.and_then(|answer| answer.event)
}

/// The page, or its settings for htmx. `sent`: the settings as they were sent.
fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    event: Option<Event>,
    sent: Option<EventSettings>,
) -> impl Future<Output = Result<Response, Failure>> {
    Box::pin(async move {
        let shell = page_frame::load_asked(engine, &visit.member, PATH, &request.headers);
        let (shell, zone) = tokio::join!(shell, visit.timezone(engine));
        let (Some((shell, state)), zone) = (shell?, zone?) else {
            return Ok(StatusCode::NOT_FOUND.into_response());
        };
        let is_htmx = is_from_htmx(&request.headers);
        let is_off = state.is_off(MODULE);
        let event = event.filter(|_| !is_off);
        let mut page = EditorPage {
            is_off,
            module: PageModule::of(&state, visit.guild_id(), MODULE, PATH),
            title: event.as_ref().map_or_else(
                || text("eve_custom_editor_title"),
                |event| event.title.clone(),
            ),
            description: event.as_ref().map_or_else(String::new, |event| {
                let kind = sections::kind_label(&event.kind);
                text_with("eve_editor_desc", &[("type", &kind)])
            }),
            back: link_to(visit.guild_id(), PATH),
            event: None,
            questions: None,
            challenges: Vec::new(),
            text: kept_texts(texts::TEXTS),
        };
        if let Some(event) = event {
            let form = match sent {
                Some(sent) => sent,
                None => {
                    let config = event.config();
                    let mut form = with_choices(&request, visit, &event).await;
                    form.show(&event.edited(&config), &zone);
                    form
                }
            };
            if !is_htmx {
                page.questions = (event.kind == "QUIZ").then(|| Questions {
                    rows: QuestionRow::of_event(&request, &event, visit.guild_id()),
                    file: request.form(QuestionsFile::NAME),
                });
                if event.kind == "CTF" {
                    page.challenges = ChallengeRow::of_event(&request, &event, visit).await;
                }
            }
            page.event = Some(Edition::of(form, &event, visit.guild_id()));
        }
        let template = if shell.is_some() { TEMPLATE } else { SETTINGS };
        Ok(render_page(
            request,
            template,
            shell.as_ref(),
            "editor",
            &page,
        ))
    })
}

impl Event {
    /// Its players are on it.
    fn is_live(&self) -> bool {
        self.status == "ONGOING"
    }

    /// The page it is run from.
    fn control(&self, guild_id: &str) -> String {
        link_to(guild_id, &format!("{PATH}/control/{}", self.id))
    }

    /// Where the member goes once it is published.
    fn after_publishing(&self, guild_id: &str) -> String {
        if self.has_registrations() || self.is_seasonal() {
            self.control(guild_id)
        } else {
            link_to(guild_id, PATH)
        }
    }
}
