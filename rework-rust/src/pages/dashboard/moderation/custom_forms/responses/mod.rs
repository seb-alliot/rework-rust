//! `/dashboard/{guild_id}/forms/{form}/responses`: what was answered, one by one
//! or put together, and the file of it all.
mod export;
mod saved;

use chrono_tz::Tz;
use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use super::{MODULE, PATH, is_form_id, responses_of, statistics::Statistics, texts};
use base::common::web::response::Failure;
use guild_custom_forms as custom_forms;
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        answers::route_answers::{path_with, read_answer},
        figures::measures::CountedTab,
        forms::htmx_forms::is_from_htmx,
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        people::shown_members::{MemberFiles, ShownMember},
        writing::translated_texts::{Texts, date_and_time, text, text_with, texts as read_texts},
    },
};
use saved::{Answer, Submissions, answerable_questions, every, read};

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
    modules: String,
    title: String,
    forms: String,
    /// The tab as it is shown.
    here: String,
    /// `None` when they can't be read.
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    total: String,
    is_empty: bool,
    tabs: Vec<CountedTab>,
    export: String,
    /// One of them, the tab's.
    list: Option<List>,
    statistics: Option<Statistics>,
}

#[derive(Serialize)]
struct List {
    count: String,
    more: Option<More>,
    responses: Vec<Row>,
}

#[derive(Serialize)]
struct More {
    href: String,
    label: String,
}

#[derive(Serialize)]
struct Row {
    id: String,
    short_id: String,
    /// What it is found by.
    words: String,
    member: Option<ShownMember>,
    tag: Option<String>,
    date: String,
    answers: Vec<Written>,
}

#[derive(Serialize)]
struct Written {
    question: String,
    answer: String,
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
        let (answer, responses) = tokio::join!(
            read_answer::<Answer>(async {
                custom_forms::read_one(
                    visit.engine(),
                    visit.member.clone(),
                    path_with("form_id", &form)?,
                )
                .await
            }),
            responses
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
        content = responses.map(|Submissions { submissions, total }| {
            let shown = from + submissions.len();
            Content {
                total: text_with(
                    if total > 1 {
                        "cfr_total_other"
                    } else {
                        "cfr_total_one"
                    },
                    &[("count", &total.to_string())],
                ),
                is_empty: total == 0,
                tabs: vec![
                    CountedTab {
                        label: text("cfr_tab_list"),
                        icon: "clipboard-list",
                        href: address.clone(),
                        active: !shows_statistics,
                        count: (!shows_statistics).then(|| shown.to_string()),
                    },
                    CountedTab {
                        label: text("cfr_tab_stats"),
                        icon: "pie-chart",
                        href: format!("{address}/{STATISTICS}"),
                        active: shows_statistics,
                        count: None,
                    },
                ],
                export: format!("{address}.csv"),
                statistics: shows_statistics.then(|| {
                    Statistics::of(&answerable_questions(&questions), &submissions, total)
                }),
                list: (!shows_statistics).then(|| List {
                    count: text_with("cfr_results", &[("count", &shown.to_string())]),
                    more: (shown < total && !submissions.is_empty()).then(|| More {
                        href: format!("{address}?from={shown}"),
                        label: text_with(
                            "cfr_load_more",
                            &[("count", &shown.to_string()), ("total", &total.to_string())],
                        ),
                    }),
                    responses: submissions
                        .into_iter()
                        .map(|one| Row::of(one, &questions, &files, &zone))
                        .collect(),
                }),
            }
        });
    }
    let page = ResponsesPage {
        is_off,
        modules: link_to(id, "/modules"),
        title,
        forms: link_to(id, PATH),
        here,
        content,
        text: read_texts(texts::RESPONSES),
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

impl Row {
    fn of(one: Submission, questions: &[Question], files: &MemberFiles, zone: &Tz) -> Self {
        let data = one.data.iter().flatten();
        let mut answers: Vec<(usize, Written)> = data
            .map(|(id, answer)| {
                let place = questions.iter().position(|question| question.id == *id);
                let written = Written {
                    question: place.map_or(id, |at| &questions[at].label).clone(),
                    answer: if answer.is_null() {
                        "-".to_string()
                    } else {
                        answer_text(answer)
                    },
                };
                (place.unwrap_or(questions.len()), written)
            })
            .collect();
        answers.sort_by_key(|(place, _)| *place);
        let member = match (&one.user_id, &one.username) {
            (None, None) => None,
            (Some(id), name) => Some(files.show(id, name.as_deref(), one.avatar_url.as_deref())),
            (None, Some(name)) => Some(ShownMember {
                file: None,
                ..files.show("", Some(name), one.avatar_url.as_deref())
            }),
        };
        Self {
            words: one.words(),
            short_id: one.id.chars().take(8).collect(),
            member,
            tag: one.user_tag,
            date: DateTime::parse_from_rfc3339(&one.created_at)
                .map(|date| date_and_time(&date.with_timezone(&Utc), zone))
                .unwrap_or_default(),
            answers: answers.into_iter().map(|(_, written)| written).collect(),
            id: one.id,
        }
    }
}
