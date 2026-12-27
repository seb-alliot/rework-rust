//! What the tickets are connected to: a key of AI, a repository of GitHub, a storage.
//! Each is drawn apart, asked for once its section shows, and drawn again after each
//! write. The bot holds the keys, which never come back from it.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::super::{PATH, texts};
use base_web::response::Failure;
use dashboard_frame::{
    staff::answers::{by_bot, from_bot, sent_form_and_values},
    visit::{
        member_visit::{OwnVisit, Visit, render_page},
        opened_page::OpenedPage,
    },
};
use guild_tickets::formulaires::{TicketAiKey, TicketRepository, TicketStorage};
use tools::{
    forms::htmx_forms::{check_token, refused, with_failure_message},
    page::page_links::link_to,
    writing::{
        local_dates::{LocalDate, Written},
        translated_texts::{Texts, text, texts as translated},
    },
};

const PART: &str = "pages/dashboard/staff/_ticket_connection.html";
/// What the template calls it.
const NAME: &str = "part";

/// What a server may connect: its name in the address, its path at the bot, what is
/// said once it is saved, once it is removed.
struct Kind {
    name: &'static str,
    at_bot: &'static str,
    saved: &'static str,
    removed: &'static str,
}

static KINDS: [Kind; 3] = [
    Kind {
        name: "ai-key",
        at_bot: "/tickets/ai-key",
        saved: "tkak_saved",
        removed: "tkak_removed",
    },
    Kind {
        name: "github",
        at_bot: "/tickets/github",
        saved: "tkgh_saved",
        removed: "tkgh_removed",
    },
    Kind {
        name: "storage",
        at_bot: "/tickets/transcript-storage",
        saved: "tks_saved",
        removed: "tks_removed",
    },
];

/// What the bot says of a connection: each has its own part of it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
struct State {
    plan_ok: bool,
    has_key: bool,
    configured: bool,
    repo: String,
    labels: Vec<String>,
    has_token: bool,
    issues_created: i64,
    enabled: bool,
    endpoint: String,
    region: String,
    bucket: String,
    prefix: String,
    access_key_id: String,
    has_secret: bool,
    archived_count: i64,
    last_ok_at: Option<DateTime<Utc>>,
    last_error: Option<String>,
    last_error_at: Option<DateTime<Utc>>,
}

/// As `components/tickets/connections.html` takes them.
#[derive(Serialize)]
struct Connection {
    address: String,
    may_save: bool,
    has_key: bool,
    is_set: bool,
    repo: String,
    labels: String,
    has_token: bool,
    created: i64,
    is_on: bool,
    endpoint: String,
    region: String,
    bucket: String,
    prefix: String,
    access_key: String,
    has_secret: bool,
    archived: i64,
    last_ok: Option<LocalDate>,
    last_error: Option<String>,
    last_error_at: Option<LocalDate>,
    test: Option<Test>,
}

/// What came of a try, once it was asked for.
#[derive(Serialize)]
struct Test {
    is_ok: bool,
    error: String,
    is_private: bool,
    has_issues: bool,
}

impl Test {
    fn of(answer: &Value) -> Self {
        let is = |name: &str| answer[name].as_bool().unwrap_or_default();
        Self {
            is_ok: is("ok"),
            error: answer["error"].as_str().unwrap_or_default().to_string(),
            is_private: is("isPrivate"),
            has_issues: is("issuesEnabled"),
        }
    }
}

/// What `PART` shows.
#[derive(Serialize)]
struct Part {
    kind: &'static str,
    connection: Connection,
    text: Texts,
}

/// The one the address names.
fn asked(request: &Page) -> Option<&'static Kind> {
    let name = request.get_path("connection")?;
    KINDS.iter().find(|kind| kind.name == name)
}

async fn drawn(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    kind: &'static Kind,
    test: Option<Test>,
) -> Result<Response, Failure> {
    let state = visit.ask_bot_or_why::<State>(kind.at_bot).await;
    let state = state.map_err(from_bot)?;
    let zone = visit.timezone(engine).await?;
    let date =
        |at: Option<DateTime<Utc>>| at.map(|at| LocalDate::of(&at, Written::DayAndTime, &zone));
    let part = Part {
        kind: kind.name,
        connection: Connection {
            address: link_to(
                visit.guild_id(),
                &format!("{PATH}/config/connections/{}", kind.name),
            ),
            may_save: state.plan_ok,
            has_key: state.has_key,
            is_set: state.configured,
            repo: state.repo,
            labels: state.labels.join(", "),
            has_token: state.has_token,
            created: state.issues_created,
            is_on: state.enabled,
            endpoint: state.endpoint,
            region: state.region,
            bucket: state.bucket,
            prefix: state.prefix,
            access_key: state.access_key_id,
            has_secret: state.has_secret,
            archived: state.archived_count,
            last_ok: date(state.last_ok_at),
            last_error: state.last_error,
            last_error_at: date(state.last_error_at),
            test,
        },
        text: translated(texts::TEXTS),
    };
    Ok(render_page(request, PART, None, NAME, &part))
}

/// `GET /tickets/config/connections/{connection}`.
pub async fn connection(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(kind) = asked(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    drawn(&engine, &visit, request, kind, None).await
}

/// What the form of `kind` holds, as the bot reads it.
async fn body_of(kind: &Kind, request: &Page) -> Result<Map<String, Value>, Failure> {
    match kind.name {
        "ai-key" => Ok(sent_form_and_values::<TicketAiKey>(request).await?.1),
        "storage" => Ok(sent_form_and_values::<TicketStorage>(request).await?.1),
        _ => {
            let (_, mut body) = sent_form_and_values::<TicketRepository>(request).await?;
            let labels = body.get("labels").and_then(Value::as_str);
            let labels: Vec<&str> = labels.unwrap_or_default().split(',').collect();
            let labels = json!(labels);
            body.insert("labels".into(), labels);
            Ok(body)
        }
    }
}

/// `POST /tickets/config/connections/{connection}/save`.
pub async fn save_connection(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(kind) = asked(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let saved = async {
        let body = body_of(kind, &request).await?;
        by_bot(&visit, Method::PUT, kind.at_bot, body).await
    }
    .await;
    if let Err(failure) = saved {
        return Ok(refused_from(&visit, &request, failure).await);
    }
    let part = drawn(&engine, &visit, request, kind, None).await?;
    Ok(with_failure_message(part, &text(kind.saved)))
}

/// `POST /tickets/config/connections/{connection}/delete`.
pub async fn remove_connection(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let Some(kind) = asked(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let removed = by_bot(&visit, Method::DELETE, kind.at_bot, Map::new()).await;
    if let Err(failure) = removed {
        return Ok(refused_from(&visit, &request, failure).await);
    }
    let part = drawn(&engine, &visit, request, kind, None).await?;
    Ok(with_failure_message(part, &text(kind.removed)))
}

/// `POST /tickets/config/connections/{connection}/test`: tries what is saved.
pub async fn test_connection(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let Some(kind) = asked(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let path = format!("{}/test", kind.at_bot);
    match by_bot(&visit, Method::POST, &path, Map::new()).await {
        Ok(answer) => drawn(&engine, &visit, request, kind, Some(Test::of(&answer))).await,
        Err(failure) => Ok(refused_from(&visit, &request, failure).await),
    }
}

async fn refused_from(visit: &Visit, request: &Page, failure: Failure) -> Response {
    let address = OpenedPage::of(visit, request, PATH).address();
    refused(request, failure, &address).await
}
