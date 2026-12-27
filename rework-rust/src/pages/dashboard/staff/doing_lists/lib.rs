//! `/dashboard/{guild_id}/doing-lists`: the lists of the server, and under
//! `/{list_id}` one of them as a board, as `DoingLists.svelte` shows them. The
//! form of a list opens at `?list={id}`, that of a step at `?step={id}` (`new` for
//! one to add), and the script of the page asks for the file of a card with
//! `?card={id}&part=1`.
mod board;
mod card_file;
mod index;
mod kinds;
mod opened_card;
mod routes;
mod saved;
mod texts;
mod thread;
mod writes;

use std::borrow::Cow;

use chrono_tz::Tz;
use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use self::{
    board::{Board, Known, Reader, StepForm},
    index::{ListCard, ListForm, ListOptions, NEW},
    saved::{BoardAnswer, List, ListsAnswer},
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{
        page_frame::{self, Overview},
        page_module::PageModule,
    },
    visit::member_visit::{Visit, render_page},
};
use guild_doing_lists as doing_lists;
use opened_card::{linkable, show_card};
use tools::{
    answers::route_answers::{path_with, read_answer},
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::translated_texts::{Texts, text, texts},
};

pub use routes::routes;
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
struct Open<'a> {
    /// Its page: the script asks it for the file of a card.
    here: &'a str,
    options: ListOptions,
    /// `None` when the bot doesn't give its steps and its cards.
    board: Option<Board<'a>>,
}

/// What `pages/dashboard/staff/_doing_lists_content.html` shows.
#[derive(Serialize)]
struct DoingListsPage<'a> {
    is_off: bool,
    module: PageModule,
    may_edit: bool,
    title: Cow<'a, str>,
    description: Cow<'a, str>,
    /// The page of all the lists.
    lists: &'a str,
    /// The bot doesn't give the lists.
    has_failed: bool,
    /// The address names a list the server doesn't have.
    is_missing: bool,
    /// Without a list in the address.
    index: Vec<ListCard<'a>>,
    open: Option<Open<'a>>,
    /// The page as it is, where a form opens.
    here: &'a str,
    /// The open form, one at most.
    form: Option<ListForm<'a>>,
    step_form: Option<StepForm<'a>>,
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

/// The page of the list `list_id`, of all of them when it is empty, or its part for
/// htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    list_id: &str,
    asked: &Asked,
) -> Result<Response, Failure> {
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
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let held = Held {
        lists: lists.map(|answer| answer.lists),
        answer,
        all: link_to(visit.guild_id(), PATH),
        zone: zone?,
        rights: Rights::of(visit, &state),
        member_id: &visit.member.session.user_id,
    };
    let list = held.named(list_id);
    let here = match list {
        Some(list) => format!("{}/{}", held.all, list.id),
        None => held.all.clone(),
    };
    let page = DoingListsPage {
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, visit.guild_id(), MODULE, PATH),
        may_edit: held.rights.may_edit,
        title: list.map_or_else(|| text("dl_page_title").into(), |list| (&list.name).into()),
        description: match list {
            Some(list) => list.description.as_deref().unwrap_or_default().into(),
            None => text("dl_page_desc").into(),
        },
        has_failed: held.lists.is_none(),
        is_missing: held.lists.is_some() && !list_id.is_empty() && list.is_none(),
        index: match (&held.lists, list_id) {
            (Some(lists), "") => lists
                .iter()
                .map(|list| ListCard::of(list, &held.all, held.rights))
                .collect(),
            _ => Vec::new(),
        },
        open: list.map(|list| held.opened(list, &here)),
        form: held.list_form(asked, &here),
        step_form: list.and_then(|_| held.step_form(asked, &here)),
        here: &here,
        lists: &held.all,
        text: texts(texts::TEXTS),
    };
    Ok(if is_from_htmx(&request.headers) {
        render_page(request, PART, None, NAME, &page)
    } else {
        render_page(request, TEMPLATE, Some(&shell), NAME, &page)
    })
}

/// What was read for the page.
struct Held<'a> {
    lists: Option<Vec<List>>,
    /// The board of the list of the address.
    answer: Option<BoardAnswer>,
    /// The page of all the lists.
    all: String,
    zone: Tz,
    rights: Rights,
    member_id: &'a str,
}

impl Held<'_> {
    /// As the lists of the server name it.
    fn named(&self, id: &str) -> Option<&List> {
        self.lists.iter().flatten().find(|list| list.id == id)
    }

    fn opened<'a>(&'a self, list: &'a List, here: &'a str) -> Open<'a> {
        let reader = Reader {
            here,
            rights: self.rights,
            member_id: self.member_id,
            zone: &self.zone,
        };
        let answer = self.answer.as_ref();
        Open {
            here,
            options: ListOptions::of(list, &self.all, self.rights, true),
            board: answer
                .map(|answer| Board::of(&Known::of(answer, &list.key), &list.modules, &reader)),
        }
    }

    fn list_form<'a>(&'a self, asked: &Asked, here: &'a str) -> Option<ListForm<'a>> {
        let asked = asked.list.as_deref().filter(|_| self.rights.may_edit)?;
        let list = match asked {
            NEW => None,
            asked => Some(self.named(asked)?),
        };
        Some(ListForm::of(list, &self.all, here))
    }

    fn step_form<'a>(&'a self, asked: &Asked, here: &'a str) -> Option<StepForm<'a>> {
        let asked = asked.step.as_deref().filter(|_| self.rights.may_edit)?;
        let answer = self.answer.as_ref()?;
        StepForm::of(&Known::of(answer, &answer.list.key), asked, here)
    }
}

/// The steps and the cards of a list.
async fn read_board(visit: &Visit, list_id: &str) -> Option<BoardAnswer> {
    read_answer::<BoardAnswer>(async {
        let list = path_with("list_id", list_id)?;
        doing_lists::read_one(visit.engine(), visit.member.clone(), list).await
    })
    .await
}
