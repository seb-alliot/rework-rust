//! What the page shows of what is asked.
use runique::{http::request::Request as Page, prelude::*};

use super::{
    Asked, MODULE, PART, PATH, TEMPLATE, address_of, answer, event_in, query_of, texts::TEXTS,
};
use crate::{
    answer::{Answer, TournamentAnswer},
    followed_event::{At, Followed, Known},
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    people::shown_members::MemberFiles,
    visit::member_visit::{Visit, render_page},
};
use guild_events::{self as events, formulaires::SeedSwap};
use tools::{
    answers::route_answers::{path_with, read_answer},
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

/// What `pages/dashboard/moderation/event_control.html` shows.
#[derive(Serialize)]
struct ControlPage {
    is_off: bool,
    module: PageModule,
    title: String,
    description: String,
    back: String,
    edit: String,
    /// The page's own, and what its tab adds to it.
    address: String,
    query: String,
    /// `None` when the bot doesn't answer, or doesn't know the event.
    event: Option<Followed>,
    text: &'static Texts,
}

pub(super) fn kind_of(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "TOURNAMENT" => ("ev_type_tournament", "trophy"),
        "QUIZ" => ("ev_type_quiz", "help-circle"),
        "CTF" => ("ev_type_ctf", "flag"),
        "ADVENT" => ("ev_type_advent", "gift"),
        "EGG_HUNT" => ("ev_type_egg_hunt", "sparkles"),
        _ => ("ev_type_custom", "calendar"),
    }
}

pub(super) fn status(status: &str) -> String {
    match status {
        "DRAFT" => text("ev_status_draft"),
        "PUBLISHED" => text("ev_status_published"),
        "ONGOING" => text("ev_status_ongoing"),
        "COMPLETED" => text("ev_status_completed"),
        "CANCELLED" => text("ev_status_cancelled"),
        other => other.to_string(),
    }
}

pub(super) async fn read_tournament(visit: &Visit, event_id: &str) -> Option<answer::Tournament> {
    let answer: Option<TournamentAnswer> = read_answer(async {
        let path = path_with("event_id", event_id)?;
        events::tournament::read(visit.engine(), visit.member.clone(), path).await
    })
    .await;
    answer.and_then(|answer| answer.tournament)
}

/// The page, or its content for htmx.
pub(super) async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    Asked { tab }: Asked,
) -> Result<Response, Failure> {
    let Some(event_id) = event_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (shell, answer, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<Answer>(async {
            events::reading::read_one(
                visit.engine(),
                visit.member.clone(),
                path_with("event_id", &event_id)?,
            )
            .await
        }),
        visit.timezone(engine),
    );
    let (Some((shell, state)), zone) = (shell?, zone?) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let guild_id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let event = answer.and_then(|answer| answer.event).filter(|_| !is_off);
    let label = event.as_ref().map(|event| text(kind_of(&event.kind).0));
    let own = address_of(guild_id, &event_id);

    let followed = match &event {
        Some(event) => {
            let known = Known::ask(visit, event, &event_id).await;
            let at = At {
                guild_id,
                event_id: &event_id,
                own: &own,
                tab: tab.as_deref(),
                files: &MemberFiles::of(visit, &state),
                zone: &zone,
            };
            Some(Followed::of(event, &known, &at, || {
                request.form(SeedSwap::NAME)
            }))
        }
        None => None,
    };

    let page = ControlPage {
        is_off,
        module: PageModule::of(&state, guild_id, MODULE, PATH),
        title: event.map_or_else(|| text("evc_pilot_title"), |event| event.title),
        description: label
            .map(|label| text_with("evc_page_desc", &[("type", &label)]))
            .unwrap_or_default(),
        back: link_to(guild_id, PATH),
        edit: link_to(guild_id, &format!("/events/edit/{event_id}")),
        query: query_of(tab.as_deref()),
        address: own,
        event: followed,
        text: kept_texts(TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "control", &page))
}
