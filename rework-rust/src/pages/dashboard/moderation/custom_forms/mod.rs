//! `/dashboard/{guild_id}/forms`: the forms of the server, those that recruit,
//! and the Discord messages that say which are open.
pub mod builder;
mod cards;
mod panels;
pub mod responses;
mod statistics;
mod texts;

use runique::prelude::*;

use crate::common::response::Failure;
use crate::guild::custom_forms;
use crate::guild::language;
use crate::guild::recruitment::status_panels;
use crate::guild::staff::poles;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices,
        member_visit::Visit,
        page_links::{home_of, link_to},
        translated_texts::{Texts, texts},
    },
};
use cards::{Card, Forms, Hierarchies};
use panels::{PanelList, Panels};

const TEMPLATE: &str = "pages/dashboard/moderation/custom_forms.html";
const PATH: &str = "/forms";
const MODULE: &str = "custom_forms";

/// `/language`, the one of the bot on the server.
#[derive(Deserialize)]
struct Language {
    locale: String,
}

/// What `pages/dashboard/moderation/custom_forms.html` shows.
#[derive(Serialize)]
struct FormsPage {
    is_off: bool,
    modules: String,
    may_manage: bool,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    cards: Vec<Card>,
    panels: PanelList,
    /// The first question of a new form.
    first_question: &'static str,
    /// Where a new form is built.
    builder: String,
}

pub async fn custom_forms(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Some((shell, state)) = page_frame::load(&engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let content = async {
        if is_off {
            return None;
        }
        let (forms, hierarchies, panels, channels, language) = tokio::join!(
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
            form_choices::writable_channels(&visit),
            read_answer::<Language>(language::read(visit.engine(), visit.member.clone())),
        );
        let forms = forms?.forms;
        let hierarchies = hierarchies.unwrap_or_default().hierarchies;
        Some(Content {
            panels: PanelList::of(panels, &forms, channels.unwrap_or_default()),
            cards: forms
                .into_iter()
                .map(|form| Card::of(form, &hierarchies, id))
                .collect(),
            // Kept in the form: in the language of the server, not the reader's.
            first_question: if language.is_some_and(|language| language.locale == "fr") {
                "Nom / Pseudo"
            } else {
                "Name / Username"
            },
            builder: builder_of(id, "{form.id}"),
        })
    }
    .await;
    let page = FormsPage {
        is_off,
        modules: link_to(id, "/modules"),
        may_manage,
        content,
        text: texts(texts::FORMS),
    };
    Ok(visit.show(TEMPLATE, &shell, "forms", &page).await)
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
