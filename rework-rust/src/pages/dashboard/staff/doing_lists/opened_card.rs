//! The card opened over a list, and the cards that can be linked to it.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{CARD, FOUND, PATH, Rights, read_board, texts::TEXTS};
use crate::{
    board::Known,
    card_file::{CardFile, Found, Opening},
    saved::{AssigneesAnswer, SearchAnswer, ThreadAnswer},
};
use base::common::web::response::Failure;
use guild_doing_lists as doing_lists;
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        answers::route_answers::{path_of, query_in, read_answer},
        page::{
            member_visit::{Visit, render_page},
            page_links::{link_to, query_of},
        },
        writing::translated_texts::{Texts, texts},
    },
};

/// What `pages/dashboard/staff/doing_lists_card.html` shows.
#[derive(Serialize)]
struct CardPart {
    file: Option<CardFile>,
    text: Texts,
}

/// What `pages/dashboard/staff/doing_lists_found.html` shows.
#[derive(Serialize)]
struct FoundCards {
    cards: Vec<Found>,
    /// Something was looked for.
    is_asked: bool,
    text: Texts,
}

/// `GET /doing-lists/{list_id}/cards/{item_id}/linkable?q=`: the cards of the server
/// this one can be tied to.
pub async fn linkable(visit: Visit, request: Page) -> Result<Response, Failure> {
    let asked = request
        .get_query("q")
        .unwrap_or_default()
        .trim()
        .to_string();
    let card_id = request.get_path("item_id").unwrap_or_default();
    let found = read_answer::<SearchAnswer>(async {
        let asked = query_in(&query_of(&[("q", &asked)]))?;
        doing_lists::search(visit.engine(), visit.member.clone(), asked).await
    })
    .await;
    let found = found.map(|found| found.items).unwrap_or_default();
    let others = found.iter().filter(|card| card.id != card_id);
    let page = FoundCards {
        cards: others.map(Found::of).collect(),
        is_asked: !asked.is_empty(),
        text: texts(TEXTS),
    };
    Ok(render_page(request, FOUND, None, "found", &page))
}

/// The file of a card, empty when the list has no such card.
pub(super) async fn show_card(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    list_id: &str,
    card_id: &str,
) -> Result<Response, Failure> {
    let (shell, zone, answer, assignees, thread) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
        read_board(visit, list_id),
        read_answer::<AssigneesAnswer>(doing_lists::read_assignees(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer::<ThreadAnswer>(async {
            let card = path_of(json!({ "list_id": list_id, "item_id": card_id }))?;
            doing_lists::card_thread::read_thread(visit.engine(), visit.member.clone(), card).await
        }),
    );
    let Some((_, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let lists = link_to(visit.guild_id(), PATH);
    let assignees = assignees.map(|answer| answer.members).unwrap_or_default();
    let file = answer.as_ref().and_then(|answer| {
        let opening = Opening {
            guild_id: visit.guild_id(),
            lists: &lists,
            list_id: &answer.list.id,
            member_id: visit.member.session.user_id.as_str(),
            rights: Rights::of(visit, &state),
            zone: &zone,
        };
        CardFile::of(
            &Known::of(answer, &answer.list.key),
            card_id,
            &assignees,
            thread.as_ref().map(|answer| answer.events.as_slice()),
            &opening,
        )
    });
    let part = CardPart {
        file,
        text: texts(TEXTS),
    };
    Ok(render_page(request, CARD, None, "card", &part))
}
