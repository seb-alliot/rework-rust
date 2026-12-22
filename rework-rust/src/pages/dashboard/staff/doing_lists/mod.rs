//! `/dashboard/{guild_id}/doing-lists`: the lists of the server, and under
//! `/{list_id}` one of them as a board, as `DoingLists.svelte` shows them. The
//! script of the page asks for the file of a card with `?card=…&part=1`.
mod board;
mod card_file;
mod index;
mod kinds;
mod saved;
mod texts;
mod thread;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    prelude::*,
};

use self::{
    board::{Board, Known, Reader},
    card_file::{CardFile, Opening},
    index::{ListCard, ListForm, ListOptions},
    saved::{AssigneesAnswer, BoardAnswer, ListsAnswer, ThreadAnswer},
};
use crate::common::response::Failure;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, text, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/staff/doing_lists.html";
const CARD: &str = "pages/dashboard/staff/doing_lists_card.html";
const PATH: &str = "/doing-lists";
const MODULE: &str = "doing_lists";

#[derive(Default, Deserialize)]
pub struct InPath {
    list_id: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    card: Option<String>,
    part: Option<String>,
}

/// What the reader may do with the lists.
#[derive(Clone, Copy)]
pub struct Rights {
    /// Makes and changes lists, steps and cards.
    pub may_edit: bool,
    /// Deletes a list.
    pub may_delete: bool,
    /// Removes the comments of others.
    pub is_admin: bool,
}

/// The list the page is on.
#[derive(Serialize)]
struct Open {
    /// Its page: the script asks it for the file of a card.
    here: String,
    options: ListOptions,
    /// `None` when the bot doesn't give its steps and its cards.
    board: Option<Board>,
}

/// What `pages/dashboard/staff/doing_lists.html` shows.
#[derive(Serialize)]
struct DoingListsPage {
    is_off: bool,
    modules: String,
    may_edit: bool,
    title: String,
    description: String,
    /// The page of all the lists.
    lists: String,
    /// The bot doesn't give the lists.
    has_failed: bool,
    /// The address names a list the server doesn't have.
    is_missing: bool,
    /// Without a list in the address.
    index: Vec<ListCard>,
    open: Option<Open>,
    form: ListForm,
    text: Texts,
}

/// What `pages/dashboard/staff/doing_lists_card.html` shows.
#[derive(Serialize)]
struct CardPart {
    file: Option<CardFile>,
    text: Texts,
}

pub async fn doing_lists(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let InPath { list_id } = in_path.map(|Path(in_path)| in_path).unwrap_or_default();
    let Query(asked) = asked.unwrap_or_default();
    let board_path = list_id
        .as_deref()
        .map(|id| format!("{PATH}/{}", urlencoding::encode(id)));
    let (shell, zone, lists, answer) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        visit.timezone(&engine),
        visit.ask_bot::<ListsAnswer>(PATH),
        async {
            match &board_path {
                Some(path) => visit.ask_bot::<BoardAnswer>(path).await,
                None => None,
            }
        },
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let is_admin = visit.member.access.can_manage_settings();
    let rights = Rights {
        may_edit: is_admin || state.may_moderate(MODULE) || state.may_configure(MODULE),
        may_delete: is_admin || state.may_delete(MODULE),
        is_admin,
    };
    let here = link_to(id, PATH);
    let api = format!("/api/dashboard/guilds/{id}{PATH}");
    let member_id = visit.member.session.user_id.as_str();

    if let (Some(card_id), Some(_)) = (&asked.card, &asked.part) {
        let file = match &answer {
            Some(answer) => {
                let thread = format!(
                    "{PATH}/{}/items/{}/events",
                    answer.list.id,
                    urlencoding::encode(card_id)
                );
                let assignees = format!("{PATH}/assignees");
                let (assignees, thread) = tokio::join!(
                    visit.ask_bot::<AssigneesAnswer>(&assignees),
                    visit.ask_bot::<ThreadAnswer>(&thread),
                );
                let assignees = assignees.map(|answer| answer.members).unwrap_or_default();
                let opening = Opening {
                    guild_id: id,
                    lists: &here,
                    api: &api,
                    list_id: &answer.list.id,
                    member_id,
                    rights,
                    zone: &zone,
                };
                CardFile::of(
                    &Known::of(answer, &answer.list.key),
                    card_id,
                    &assignees,
                    thread.as_ref().map(|answer| answer.events.as_slice()),
                    &opening,
                )
            }
            None => None,
        };
        let part = CardPart {
            file,
            text: texts(texts::TEXTS),
        };
        return Ok(visit.show_part(CARD, "card", &part).await);
    }

    let lists = lists.map(|answer| answer.lists);
    // The list of the address, as the lists of the server name it.
    let list = list_id
        .as_deref()
        .zip(lists.as_deref())
        .and_then(|(id, lists)| lists.iter().find(|list| list.id == id));
    let open = list.map(|list| {
        let list_api = format!("{api}/{}", list.id);
        let reader = Reader {
            api: &list_api,
            rights,
            member_id,
            zone: &zone,
        };
        Open {
            here: format!("{here}/{}", list.id),
            options: ListOptions::of(list, &api, &here, rights, true),
            board: answer
                .as_ref()
                .map(|answer| Board::of(&Known::of(answer, &list.key), &list.modules, &reader)),
        }
    });
    let index = match (&lists, &list_id) {
        (Some(lists), None) => lists
            .iter()
            .map(|list| ListCard::of(list, &api, &here, rights))
            .collect(),
        _ => Vec::new(),
    };
    let page = DoingListsPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        may_edit: rights.may_edit,
        title: list.map_or_else(|| text("dl_page_title"), |list| list.name.clone()),
        description: match list {
            Some(list) => list.description.clone().unwrap_or_default(),
            None => text("dl_page_desc"),
        },
        has_failed: lists.is_none(),
        is_missing: lists.is_some() && list_id.is_some() && list.is_none(),
        index,
        open,
        form: ListForm::of(&api, &here),
        lists: here,
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "lists", &page).await)
}
