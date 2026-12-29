//! `/dashboard/{guild_id}/forms`: the forms of the server, those that recruit,
//! and the Discord messages that say which are open.
pub mod builder;
mod cards;
mod panels;
pub mod responses;
mod routes;
mod saved_form;
mod statistics;
mod texts;
mod writes;

pub use routes::routes;
use runique::{http::request::Request as Page, prelude::*};

pub use writes::{
    change_form, change_switch, create_form, new_step, remove_panel, save_panel, save_setting,
    save_steps,
};

use base_web::response::Failure;
use cards::{Card, Forms, Hierarchies};
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use guild_custom_forms as custom_forms;
use guild_recruitment::status_panels;
use guild_staff::organisation::poles;
use panels::{PanelList, Panels};
use tools::{
    answers::route_answers::{query_in, read_answer},
    page::page_links::{home_of, link_to},
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};

const TEMPLATE: &str = "pages/dashboard/moderation/custom_forms.html";
/// What its forms and its buttons change, for htmx.
const PART: &str = "pages/dashboard/moderation/_custom_forms_content.html";
const PATH: &str = "/forms";
const MODULE: &str = "custom_forms";

/// What `pages/dashboard/moderation/custom_forms.html` shows.
#[derive(Serialize)]
struct FormsPage {
    is_off: bool,
    module: PageModule,
    may_manage: bool,
    /// The page, before the address of a change.
    address: String,
    /// The clock the closing dates are written on, until the browser gives its own.
    zone: String,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Content {
    cards: Vec<Card>,
    panels: PanelList,
}

pub async fn custom_forms(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    show(&engine, &visit, request).await
}

/// The page, or its content for htmx.
async fn show(engine: &AEngine, visit: &Visit, request: Page) -> Result<Response, Failure> {
    let Some((shell, state)) =
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers).await?
    else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let zone = visit.timezone(engine).await?;
    let content = async {
        if is_off {
            return None;
        }
        let (forms, hierarchies, panels, channels) = tokio::join!(
            read_answer::<Forms>(async {
                custom_forms::read(
                    visit.engine(),
                    visit.member.clone(),
                    query_in("/custom-forms")?,
                )
                .await
            }),
            read_answer::<Hierarchies>(poles::read(visit.engine(), visit.member.clone())),
            read_answer::<Panels>(status_panels::read(visit.engine(), visit.member.clone())),
            server_choices::writable_channels(visit),
        );
        let forms = forms?.forms;
        let hierarchies = hierarchies.unwrap_or_default().hierarchies;
        Some(Content {
            panels: PanelList::of(panels, &forms, channels.unwrap_or_default()),
            cards: forms
                .into_iter()
                .map(|form| Card::of(form, &hierarchies, id, &zone))
                .collect(),
        })
    }
    .await;
    let page = FormsPage {
        is_off,
        module: PageModule::of(&state, id, MODULE, PATH),
        may_manage,
        address: address_of(id),
        zone: zone.name().to_string(),
        content,
        text: kept_texts(texts::FORMS),
    };
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "forms",
        &page,
    ))
}

fn address_of(guild_id: &str) -> String {
    link_to(guild_id, PATH)
}

/// Where a form is edited.
fn builder_of(guild_id: &str, form: &str) -> String {
    format!("{}{PATH}/builder/{form}", home_of(guild_id))
}

/// Where the responses of a form are read.
fn responses_of(guild_id: &str, form: &str) -> String {
    format!("{}{PATH}/{form}/responses", home_of(guild_id))
}

/// The one in the address of a page goes in an address of the bot.
fn is_form_id(id: &str) -> bool {
    id.bytes()
        .all(|one| one.is_ascii_alphanumeric() || one == b'-' || one == b'_')
}
