//! `/dashboard/{guild_id}/forms/{form}/responses`: what was answered, one by one
//! or put together, and the file of it all.
use chrono_tz::Tz;
use runique::prelude::serde_json::{Map, Value};
use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use super::{MODULE, PATH, is_form_id, responses_of, statistics::Statistics, texts};
use crate::common::response::Failure;
use crate::guild::custom_forms;
use crate::pages::dashboard::shared::route_answers::{path_with, query_in, read_answer};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        csv_file::CsvFile,
        htmx_forms::is_from_htmx,
        measures::CountedTab,
        member_visit::{Visit, render_page},
        page_links::link_to,
        shown_members::{MemberFiles, ShownMember},
        translated_texts::{Texts, date_and_time, text, text_with, texts as read_texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/moderation/form_responses.html";
/// What its tabs change, for htmx.
const PART: &str = "pages/dashboard/moderation/_form_responses_content.html";
const STATISTICS: &str = "stats";
/// Shown at once, then at each « load more ».
const SHOWN: usize = 100;
/// The most the route gives at once.
const READ: usize = 250;
/// A question that only heads a part of the form.
const HEADING: &str = "section_header";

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

/// `/custom-forms/{id}`.
#[derive(Deserialize)]
struct Answer {
    form: Form,
}

#[derive(Deserialize)]
struct Form {
    name: String,
    structure: Option<Structure>,
}

#[derive(Deserialize)]
struct Structure {
    #[serde(default)]
    fields: Vec<Question>,
}

#[derive(Deserialize)]
pub struct Question {
    pub id: String,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub options: Vec<String>,
}

/// `/custom-forms/{id}/submissions`.
#[derive(Deserialize)]
struct Submissions {
    submissions: Vec<Submission>,
    total: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Submission {
    id: String,
    user_id: Option<String>,
    username: Option<String>,
    user_tag: Option<String>,
    avatar_url: Option<String>,
    /// By question.
    pub data: Option<Map<String, Value>>,
    created_at: String,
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
                statistics: shows_statistics
                    .then(|| Statistics::of(&asked_in(&questions), &submissions, total)),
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

/// `/forms/{form}/responses.csv`: a column for each question, then one for each of
/// those taken away since.
pub async fn export_responses(
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Some(InPath { form, .. }) = known(in_path) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let search = asked
        .map(|Query(asked)| asked.q.to_lowercase())
        .unwrap_or_default();
    let (answer, responses) = tokio::join!(
        read_answer::<Answer>(async {
            custom_forms::read_one(
                visit.engine(),
                visit.member.clone(),
                path_with("form_id", &form)?,
            )
            .await
        }),
        every(&visit, &form)
    );
    let (Some(Answer { form: read }), Some(responses)) = (answer, responses) else {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    };
    // A file with some of them missing would pass for whole.
    if responses.submissions.len() < responses.total {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    }
    let questions = read.structure.map(|all| all.fields).unwrap_or_default();
    let found: Vec<&Submission> = responses
        .submissions
        .iter()
        .filter(|one| one.words().contains(&search))
        .collect();
    let mut columns: Vec<(&str, &str)> = asked_in(&questions)
        .into_iter()
        .map(|question| (question.id.as_str(), question.label.as_str()))
        .collect();
    let answered = found.iter().filter_map(|one| one.data.as_ref());
    for id in answered.flat_map(Map::keys) {
        let is_known = questions.iter().any(|question| question.id == *id)
            || columns.iter().any(|(known, _)| known == id);
        if !is_known {
            columns.push((id, id));
        }
    }
    let titles = ["cfr_discord_id", "cfr_col_user", "cfr_tag", "cfr_col_date"].map(text);
    let mut file = CsvFile::with_titles(
        ["ID"]
            .into_iter()
            .chain(titles.iter().map(String::as_str))
            .chain(columns.iter().map(|(_, label)| *label)),
    );
    for one in found {
        let answers: Vec<String> = columns
            .iter()
            .map(|(id, _)| one.answer(id).map(written).unwrap_or_default())
            .collect();
        let about = [
            Some(&one.id),
            one.user_id.as_ref(),
            one.username.as_ref(),
            one.user_tag.as_ref(),
            Some(&one.created_at),
        ];
        file.add(
            about
                .into_iter()
                .map(|cell| cell.map_or("", String::as_str))
                .chain(answers.iter().map(String::as_str)),
        );
    }
    let day = Utc::now().format("%Y-%m-%d");
    Ok(file.download(&format!("responses-{form}_{day}.csv")))
}

fn known(in_path: Result<Path<InPath>, PathRejection>) -> Option<InPath> {
    let Path(in_path) = in_path.ok()?;
    is_form_id(&in_path.form).then_some(in_path)
}

async fn read(visit: &Visit, form: &str, from: usize, count: usize) -> Option<Submissions> {
    read_answer(async {
        let part = query_in(&format!("/submissions?limit={count}&offset={from}"))?;
        let path = path_with("form_id", form)?;
        custom_forms::submissions::read(visit.engine(), visit.member.clone(), path, part).await
    })
    .await
}

/// All of them; those read until then if the next ones can't be.
async fn every(visit: &Visit, form: &str) -> Option<Submissions> {
    let mut all = read(visit, form, 0, READ).await?;
    let mut from = all.submissions.len();
    while from < all.total {
        let Some(next) = read(visit, form, from, READ).await else {
            break;
        };
        if next.submissions.is_empty() {
            all.total = all.submissions.len();
            break;
        }
        from += next.submissions.len();
        // One that comes meanwhile moves the others.
        for one in next.submissions {
            if !all.submissions.iter().any(|known| known.id == one.id) {
                all.submissions.push(one);
            }
        }
        all.total = next.total.max(all.submissions.len());
    }
    if from >= all.total {
        all.total = all.submissions.len();
    }
    Some(all)
}

fn asked_in(questions: &[Question]) -> Vec<&Question> {
    questions
        .iter()
        .filter(|question| question.kind != HEADING)
        .collect()
}

/// An answer in one line.
pub fn written(answer: &Value) -> String {
    match answer {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(all) => all.iter().map(written).collect::<Vec<_>>().join(", "),
        other => other.to_string(),
    }
}

impl Submission {
    /// What was answered to a question, if anything was.
    pub fn answer(&self, question: &str) -> Option<&Value> {
        self.data
            .as_ref()?
            .get(question)
            .filter(|answer| !answer.is_null() && answer.as_str() != Some(""))
    }

    fn words(&self) -> String {
        [
            self.user_id.as_deref(),
            self.username.as_deref(),
            self.user_tag.as_deref(),
            Some(&self.id),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase()
    }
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
                        written(answer)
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
