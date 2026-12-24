//! `/dashboard/{guild_id}/quests`: what members do to earn rewards. The quest
//! being written is in the address (`?edit={id}`, `?new=blank` or a template's
//! key); `?new` alone shows the templates.
mod bot_answers;
mod form;
pub mod objectives;
mod page_texts;
mod quest_list;
mod routes;
pub mod writes;

use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{serde_json, *},
};

use self::{form::Form, objectives::TEMPLATES};
use base::common::web::response::Failure;
use bot_answers::{Answer, Conditions, Quest, Reward};
use guild_core::access::InGuild;
use guild_quests::{QuestRights, shown_to};
use page_texts::TEXTS;
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        forms::{form_choices, htmx_forms::is_from_htmx},
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, texts},
    },
};
use quest_list::{HOURS_PER_DAY, HOURS_PER_WEEK, List, Starter, starters};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/economy/quests.html";

/// What the buttons and the form change, for htmx.
const PART: &str = "pages/dashboard/economy/_quests_content.html";

const PATH: &str = "/quests";

const MODULE: &str = "quests";

#[derive(Default, Deserialize)]
pub struct Asked {
    new: Option<String>,
    edit: Option<String>,
}

/// What `pages/dashboard/economy/quests.html` shows.
#[derive(Serialize)]
struct QuestsPage {
    is_off: bool,
    modules: String,
    may_write: bool,
    may_delete: bool,
    /// Of the page, under which its forms are sent.
    address: String,
    /// `None` when they are closed to the member.
    list: Option<List>,
    /// Shown to pick from, before the form.
    templates: Vec<Starter>,
    form: Option<Form>,
    text: Texts,
}

pub async fn quests(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, asked).await
}

/// What `asked` opens: the whole page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: Asked,
) -> Result<Response, Failure> {
    let (shell, answer) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read(engine, &visit.member),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (answer, rights) = answer?.unzip();
    let id = visit.guild_id();
    let address = link_to(id, PATH);
    let may_write = rights.as_ref().is_some_and(QuestRights::may_write);
    let form = match &answer {
        Some(answer) if may_write => form_of(engine, visit, answer, &asked).await?,
        _ => None,
    };
    let shows_templates = may_write && form.is_none() && asked.new.is_some();
    let page = QuestsPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        may_write,
        may_delete: rights.as_ref().is_some_and(QuestRights::may_delete),
        list: answer.as_ref().map(Answer::list),
        templates: if shows_templates {
            starters(&address)
        } else {
            Vec::new()
        },
        address,
        form,
        text: texts(TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "quests", &page))
}

/// The form `asked` opens, for a member who may write quests.
async fn read_form(
    engine: &AEngine,
    visit: &Visit,
    asked: &Asked,
) -> Result<Option<Form>, Failure> {
    match read(engine, &visit.member).await? {
        Some((answer, rights)) if rights.may_write() => {
            form_of(engine, visit, &answer, asked).await
        }
        _ => Ok(None),
    }
}

/// `None` when `asked` opens none.
async fn form_of(
    engine: &AEngine,
    visit: &Visit,
    answer: &Answer,
    asked: &Asked,
) -> Result<Option<Form>, Failure> {
    let edited = asked.edit.as_deref();
    let edited = edited.and_then(|id| answer.definitions.iter().find(|quest| quest.id == id));
    let template = asked.new.as_deref();
    let template = template.and_then(|key| TEMPLATES.iter().find(|start| start.key == key));
    let is_blank = asked.new.as_deref() == Some("blank");
    if edited.is_none() && template.is_none() && !is_blank {
        return Ok(None);
    }
    let (places, roles, zone) = tokio::join!(
        form_choices::places(visit),
        form_choices::roles(visit),
        visit.timezone(engine),
    );
    let known = form::Known {
        answer,
        places: places.unwrap_or_default(),
        roles: roles.unwrap_or_default(),
        address: &link_to(visit.guild_id(), PATH),
        zone: zone?,
    };
    Ok(Some(known.form(edited, template)))
}

/// The quests, with what the member may do; `None` when they are closed to them.
async fn read(
    engine: &AEngine,
    member: &InGuild,
) -> Result<Option<(Answer, QuestRights)>, Failure> {
    let (answer, rights) = match shown_to(&engine.db, member).await {
        Err(Failure::Refused(..)) => return Ok(None),
        shown => shown?,
    };
    Ok(Some((serde_json::from_value(answer)?, rights)))
}
