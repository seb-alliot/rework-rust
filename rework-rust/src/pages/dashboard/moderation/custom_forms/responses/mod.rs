//! `/dashboard/{guild_id}/forms/{form}/responses`: what was answered, one by one
//! or put together, and the file of it all.
mod export;
mod saved;
mod shown_responses;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use super::{MODULE, PATH, is_form_id, responses_of, texts};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    people::shown_members::MemberFiles,
    visit::{
        member_visit::{Visit, render_page},
        network_origins::NetworkOrigins,
    },
};
use guild_custom_forms as custom_forms;
use saved::{Answer, every, read};
use shown_responses::Content;
use tools::{
    answers::route_answers::{path_with, read_answer},
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

pub use export::export_responses;
pub use saved::{Question, Submission, answer_text};

const TEMPLATE: &str = "pages/dashboard/moderation/form_responses.html";

/// What its tabs change, for htmx.
const PART: &str = "pages/dashboard/moderation/_form_responses_content.html";

const STATISTICS: &str = "stats";

/// Shown at once, then at each « load more ».
const SHOWN: usize = 100;

/// The most the route gives at once.
const READ: usize = 250;

#[derive(Deserialize)]
pub struct InPath {
    form: String,
    tab: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    /// How many responses are shown already.
    #[serde(default)]
    from: usize,
    /// What the exported ones are searched by.
    #[serde(default)]
    q: String,
}

/// What `pages/dashboard/moderation/form_responses.html` shows.
#[derive(Serialize)]
struct ResponsesPage {
    is_off: bool,
    module: PageModule,
    title: String,
    forms: String,
    /// The tab as it is shown.
    here: String,
    /// `None` when they can't be read.
    content: Option<Content>,
    text: &'static Texts,
}

pub async fn responses(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(InPath { form, tab }) = known(in_path) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let shows_statistics = match tab.as_deref() {
        None => false,
        Some(STATISTICS) => true,
        Some(_) => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let from = asked.map(|Query(asked)| asked.from).unwrap_or_default();
    let (Some((shell, state)), zone) =
        tokio::try_join!(page_frame::load(&engine, &visit.member, PATH), async {
            Ok(visit.timezone(&engine).await?)
        },)?
    else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let address = responses_of(id, &form);
    let here = if shows_statistics {
        format!("{address}/{STATISTICS}")
    } else {
        address.clone()
    };
    let (mut title, mut content) = (text("cfr_title"), None);
    if !is_off {
        let responses = async {
            if shows_statistics {
                every(&visit, &form).await
            } else {
                read(&visit, &form, from, SHOWN).await
            }
        };
        let origins = async {
            if shows_statistics {
                NetworkOrigins::default()
            } else {
                NetworkOrigins::read(&visit).await
            }
        };
        let (answer, responses, origins) = tokio::join!(
            read_answer::<Answer>(async {
                custom_forms::read_one(
                    visit.engine(),
                    visit.member.clone(),
                    path_with("form_id", &form)?,
                )
                .await
            }),
            responses,
            origins
        );
        let (name, questions) = answer.map_or_else(
            || (None, Vec::new()),
            |Answer { form }| {
                let questions = form.structure.map(|all| all.fields).unwrap_or_default();
                (Some(form.name), questions)
            },
        );
        if let Some(name) = &name {
            title = text_with("cfr_title_named", &[("name", name)]);
        }
        let files = MemberFiles::of(&visit, &state);
        content = responses.map(|responses| {
            if shows_statistics {
                Content::of_statistics(&responses, &questions, &address)
            } else {
                Content::of_list(
                    responses, &questions, &address, from, &files, &origins, &zone,
                )
            }
        });
    }
    let page = ResponsesPage {
        is_off,
        module: PageModule::of(&state, id, MODULE, PATH),
        title,
        forms: link_to(id, PATH),
        here,
        content,
        text: kept_texts(texts::RESPONSES),
    };
    let template = if is_from_htmx(&request.headers) {
        PART
    } else {
        TEMPLATE
    };
    Ok(render_page(
        request,
        template,
        Some(&shell),
        "responses",
        &page,
    ))
}

fn known(in_path: Result<Path<InPath>, PathRejection>) -> Option<InPath> {
    let Path(in_path) = in_path.ok()?;
    is_form_id(&in_path.form).then_some(in_path)
}
