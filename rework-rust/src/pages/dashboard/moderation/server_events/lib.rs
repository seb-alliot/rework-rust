//! `/dashboard/{guild_id}/events`: the server's quizzes, tournaments and other
//! events. One is edited in `event_editor`, and run in `event_control`.
mod event_list;
mod kinds;
mod routes;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use base_web::response::Failure;
use dashboard_frame::{
    community::bot_deeds::done_by,
    layout::{page_frame, page_module::PageModule},
    visit::member_visit::{OwnVisit, Visit, render_page},
};
use entities_community_life::event::EventType;
use event_list::{Answer, Content, Shown};
use guild_events::{self as events, formulaires::NewEvent};
use kinds::{KINDS, KindCard};
use tools::{
    answers::route_answers::{path_with, read_answer},
    forms::htmx_forms::{check_action, is_from_htmx, leaving_for, refused, why_refused},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/moderation/server_events.html";

/// What the filters and the removal of an event change, for htmx.
const PART: &str = "pages/dashboard/moderation/_server_events_content.html";

const PATH: &str = "/events";
const TOURNAMENTS: &str = "/tournaments";
const MODULE: &str = "events";

const TEXTS: &[&str] = &[
    "ev_btn_delete",
    "ev_btn_edit",
    "ev_create_first",
    "ev_filter_all",
    "ev_filter_empty",
    "ev_filter_label",
    "ev_list_title",
    "ev_new_event",
    "ev_no_event_desc",
    "ev_no_event_title",
    "ev_ongoing_events",
    "ev_page_desc",
    "ev_page_title",
    "ev_participations_registrations",
    "ev_select_type_desc",
    "ev_select_type_title",
    "ev_total_events",
    "home_no_data",
    "sbx_close",
    "tn_open_public",
];

#[derive(Deserialize, Default)]
pub struct Asked {
    #[serde(default)]
    status: Shown,
}

/// What `pages/dashboard/moderation/server_events.html` shows.
#[derive(Serialize)]
struct EventsPage {
    is_off: bool,
    module: PageModule,
    address: String,
    /// The page of the other tab.
    tournaments: String,
    /// The filter, as the buttons add it to their address.
    query: String,
    /// `None` when the events can't be read.
    content: Option<Content>,
    /// Empty for who can't create one.
    kinds: Vec<KindCard>,
    /// A kind, sent by its button.
    form: NewEvent,
    text: &'static Texts,
}

pub async fn events(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(Asked { status: shown }) = asked.unwrap_or_default();
    show(&engine, &visit, request, shown).await
}

/// `POST /events`: a new draft of the kind picked, which opens in its editor.
pub async fn create_event(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let id = visit.guild_id();
    let created =
        match ValidationForm::try_form(request.form::<NewEvent>(NewEvent::NAME), &request).await {
            Err(form) => Err(why_refused(form.forms())),
            Ok(form) => {
                let kind = form.kind().unwrap_or(EventType::Custom);
                let title = KINDS.iter().find(|shown| shown.key == kind.db_value());
                let title = text(title.map_or("ev_new_event", |kind| kind.title));
                events::creation::add_draft(&engine, &visit.member, kind, &title).await
            }
        };
    match created {
        Ok(event) => {
            let editor = link_to(id, &format!("/events/edit/{event}"));
            Ok(leaving_for(&request, &editor))
        }
        Err(why) => Ok(refused(&request, why, &link_to(id, PATH)).await),
    }
}

/// `POST /events/{event_id}/delete`: its messages leave Discord too.
pub async fn delete_event(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let Query(Asked { status: shown }) = asked.unwrap_or_default();
    let page = format!("{}{}", link_to(visit.guild_id(), PATH), shown.query());
    let event = request.get_path("event_id").unwrap_or_default();
    let path = path_with("event_id", event)?;
    let member = visit.member.clone();
    let removed = done_by(events::closing::remove(visit.engine(), member, path));
    if let Err(why) = removed.await {
        return Ok(refused(&request, why, &page).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&page).into_response());
    }
    show(&engine, &visit, request, shown).await
}

/// The page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    shown: Shown,
) -> Result<Response, Failure> {
    let (shell, answer, zone) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        read_answer::<Answer>(events::reading::read(visit.engine(), visit.member.clone())),
        visit.timezone(engine),
    );
    let (Some((shell, state)), zone) = (shell?, zone?) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let access = visit.member.access;
    let may_manage =
        access.can_manage_settings() || access.can_moderate() || state.may_configure(MODULE);
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let answer = answer.filter(|_| !is_off);
    let page = EventsPage {
        is_off,
        module: PageModule::of(&state, id, MODULE, PATH),
        content: answer.map(|answer| Content::of(&answer.events, shown, id, &zone)),
        kinds: KINDS
            .iter()
            .filter(|_| may_manage && !is_off)
            .map(KindCard::of)
            .collect(),
        address: link_to(id, PATH),
        tournaments: link_to(id, TOURNAMENTS),
        query: shown.query(),
        form: request.form(NewEvent::NAME),
        text: kept_texts(TEXTS),
    };
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "events",
        &page,
    ))
}
