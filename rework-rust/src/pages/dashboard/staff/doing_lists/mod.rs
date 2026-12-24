//! `/dashboard/{guild_id}/doing-lists`: the lists of the server, and under
//! `/{list_id}` one of them as a board, as `DoingLists.svelte` shows them. The
//! form of a list opens at `?list={id}`, that of a step at `?step={id}` (`new` for
//! one to add), and the script of the page asks for the file of a card with
//! `?card={id}&part=1`.
mod board;
mod card_file;
mod index;
mod kinds;
mod saved;
mod texts;
mod thread;
mod writes;

use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use self::{
    board::{Board, Known, Reader, StepForm},
    card_file::{CardFile, Found, Opening},
    index::{ListCard, ListForm, ListOptions, NEW},
    saved::{AssigneesAnswer, BoardAnswer, ListsAnswer, SearchAnswer, ThreadAnswer},
};
use crate::common::response::Failure;
use crate::guild::doing_lists;
use crate::pages::dashboard::{
    layout::page_frame::{self, Overview, Shell},
    shared::{
        htmx_forms::is_from_htmx,
        member_visit::{Visit, render_page},
        page_links::{link_to, query_of},
        route_answers::{path_of, path_with, query_in, read_answer},
        translated_texts::{Texts, text, texts},
    },
};

pub use writes::{
    add_card, add_comment, add_link, add_step, change_card, change_comment, change_list,
    change_step, create_list, move_card, move_step, remove_card, remove_comment, remove_link,
    remove_list, remove_step,
};

const TEMPLATE: &str = "pages/dashboard/staff/doing_lists.html";
/// What the buttons and the forms change, for htmx.
const PART: &str = "pages/dashboard/staff/_doing_lists_content.html";
/// What the templates call the page.
const NAME: &str = "lists";
const CARD: &str = "pages/dashboard/staff/doing_lists_card.html";
const FOUND: &str = "pages/dashboard/staff/doing_lists_found.html";
const PATH: &str = "/doing-lists";
const MODULE: &str = "doing_lists";

#[derive(Default, Deserialize)]
pub struct Asked {
    /// The list whose form is open.
    list: Option<String>,
    /// The step whose form is open.
    step: Option<String>,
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

impl Rights {
    fn of(visit: &Visit, state: &Overview) -> Self {
        let is_admin = visit.member.access.can_manage_settings();
        Self {
            may_edit: is_admin || state.may_moderate(MODULE) || state.may_configure(MODULE),
            may_delete: is_admin || state.may_delete(MODULE),
            is_admin,
        }
    }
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

/// What `pages/dashboard/staff/_doing_lists_content.html` shows.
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
    /// The page as it is, where a form opens.
    here: String,
    /// The open form, one at most.
    form: Option<ListForm>,
    step_form: Option<StepForm>,
    text: Texts,
}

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

pub async fn doing_lists(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let list_id = request.get_path("list_id").unwrap_or_default().to_string();
    match (&asked.card, &asked.part) {
        (Some(card_id), Some(_)) => show_card(&engine, &visit, request, &list_id, card_id).await,
        _ => show(&engine, &visit, request, &list_id, &asked).await,
    }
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
        text: texts(texts::TEXTS),
    };
    Ok(render_page(request, FOUND, None, "found", &page))
}

/// The page of the list `list_id`, of all of them when it is empty, or its part for
/// htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    list_id: &str,
    asked: &Asked,
) -> Result<Response, Failure> {
    let Some((shell, page)) = load(engine, visit, list_id, asked).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok(if is_from_htmx(&request.headers) {
        render_page(request, PART, None, NAME, &page)
    } else {
        render_page(request, TEMPLATE, Some(&shell), NAME, &page)
    })
}

/// The steps and the cards of a list.
async fn read_board(visit: &Visit, list_id: &str) -> Option<BoardAnswer> {
    read_answer::<BoardAnswer>(async {
        let list = path_with("list_id", list_id)?;
        doing_lists::read_one(visit.engine(), visit.member.clone(), list).await
    })
    .await
}

/// `None` for a server the database doesn't know.
async fn load(
    engine: &AEngine,
    visit: &Visit,
    list_id: &str,
    asked: &Asked,
) -> Result<Option<(Shell, DoingListsPage)>, Failure> {
    let (shell, zone, lists, answer) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
        read_answer::<ListsAnswer>(doing_lists::read(visit.engine(), visit.member.clone())),
        async {
            if list_id.is_empty() {
                return None;
            }
            read_board(visit, list_id).await
        },
    );
    let Some((shell, state)) = shell? else {
        return Ok(None);
    };
    let zone = zone?;
    let id = visit.guild_id();
    let rights = Rights::of(visit, &state);
    let all = link_to(id, PATH);
    let lists = lists.map(|answer| answer.lists);
    let named = |id: &str| {
        let mut lists = lists.iter().flatten();
        lists.find(|list| list.id == id)
    };
    // The list of the address, as the lists of the server name it.
    let list = named(list_id);
    let here = match list {
        Some(list) => format!("{all}/{}", list.id),
        None => all.clone(),
    };
    let open = list.map(|list| {
        let reader = Reader {
            here: &here,
            rights,
            member_id: visit.member.session.user_id.as_str(),
            zone: &zone,
        };
        Open {
            here: here.clone(),
            options: ListOptions::of(list, &all, rights, true),
            board: answer
                .as_ref()
                .map(|answer| Board::of(&Known::of(answer, &list.key), &list.modules, &reader)),
        }
    });
    let index = match (&lists, list_id) {
        (Some(lists), "") => lists
            .iter()
            .map(|list| ListCard::of(list, &all, rights))
            .collect(),
        _ => Vec::new(),
    };
    let form = asked
        .list
        .as_deref()
        .filter(|_| rights.may_edit)
        .and_then(|asked| match asked {
            NEW => Some(ListForm::of(None, &all, &here)),
            asked => Some(ListForm::of(Some(named(asked)?), &all, &here)),
        });
    let step_form = asked
        .step
        .as_deref()
        .filter(|_| rights.may_edit && list.is_some())
        .zip(answer.as_ref())
        .and_then(|(asked, answer)| {
            StepForm::of(&Known::of(answer, &answer.list.key), asked, &here)
        });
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
        is_missing: lists.is_some() && !list_id.is_empty() && list.is_none(),
        index,
        open,
        here,
        form,
        step_form,
        lists: all,
        text: texts(texts::TEXTS),
    };
    Ok(Some((shell, page)))
}

/// The file of a card, empty when the list has no such card.
async fn show_card(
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
        text: texts(texts::TEXTS),
    };
    Ok(render_page(request, CARD, None, "card", &part))
}
