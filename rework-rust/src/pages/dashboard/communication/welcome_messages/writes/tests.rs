//! The tests of the welcome.
use runique::{
    axum::extract::RawQuery,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{answer, everything_in, sent_form};
use crate::{
    Tab,
    experiments::{VariantFields, new_variant},
    texts,
};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    communication::answers::written_by,
    visit::member_visit::{OwnVisit, Visit, render_page},
};
use forms_welcome_messages::free_row;
use guild_core::access::Own;
use guild_welcome_experiments::{self as welcome_experiments, formulaires::ExperimentDetails};
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::check_action,
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};

const VERSION: &str = "pages/dashboard/communication/_welcome_test_version.html";

/// A version added to a test.
#[derive(Serialize)]
struct NewVersion {
    variant: VariantFields,
    text: &'static Texts,
}

/// `POST /announcement/experiments/tests/new`
pub async fn create_experiment(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match test_in(&request).await {
        Ok(test) => {
            let member = Own(visit.member.clone());
            let test = JsonBody(test);
            written_by(welcome_experiments::create(visit.engine(), member, test)).await
        }
        Err(failure) => Err(failure),
    };
    let tab = Tab::Experiments;
    Box::pin(answer(&engine, &visit, request, tab, written, "wx_saved")).await
}

/// `POST /announcement/experiments/tests/{test_id}/{deed}`: `save`, `start`, `stop` or
/// `remove`.
pub async fn change_experiment(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let (deed, said) = match request.get_path("deed") {
        Some("save") => (Deed::Save, "wx_saved"),
        Some("start") => (Deed::Start, "wx_started"),
        Some("stop") => (Deed::Stop, "wx_stopped"),
        Some("remove") => (Deed::Remove, "wx_deleted"),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let written = change_test(&visit, &request, deed).await;
    let tab = Tab::Experiments;
    Box::pin(answer(&engine, &visit, request, tab, written, said)).await
}

/// `POST /announcement/experiments/tests/{test_id}/versions/{version}/ship`: the version
/// becomes the welcome of the server.
pub async fn ship_version(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = ship(&visit, &request).await;
    let tab = Tab::Experiments;
    Box::pin(answer(&engine, &visit, request, tab, written, "wx_shipped")).await
}

/// `GET /announcement/experiments/versions/new`: one more version, after those of the
/// form.
pub async fn new_version(
    RawQuery(query): RawQuery,
    OwnVisit(_): OwnVisit,
    request: Page,
) -> Response {
    let query = query.unwrap_or_default();
    let place = query
        .split('&')
        .filter(|sent| sent.starts_with("variant="))
        .count();
    let added = NewVersion {
        variant: new_variant(free_row(&query, "variant"), place),
        text: kept_texts(texts::TEXTS),
    };
    render_page(request, VERSION, None, "added", &added)
}

enum Deed {
    Save,
    Start,
    Stop,
    Remove,
}

async fn change_test(visit: &Visit, request: &Page, deed: Deed) -> Result<Value, Failure> {
    let id = request.get_path("test_id").unwrap_or_default();
    let id = path_with("experiment_id", id)?;
    let member = Own(visit.member.clone());
    let engine = visit.engine();
    if matches!(deed, Deed::Save) {
        let test = JsonBody(test_in(request).await?);
        return written_by(welcome_experiments::change(engine, member, id, test)).await;
    }
    check_action(request).await?;
    match deed {
        Deed::Start => written_by(welcome_experiments::start(engine, member, id)).await,
        Deed::Stop => written_by(welcome_experiments::stop(engine, member, id)).await,
        _ => written_by(welcome_experiments::remove(engine, member, id)).await,
    }
}

async fn ship(visit: &Visit, request: &Page) -> Result<Value, Failure> {
    check_action(request).await?;
    let id = request.get_path("test_id").unwrap_or_default();
    let id = path_with("experiment_id", id)?;
    let version = request.get_path("version").unwrap_or_default();
    let sent = JsonBody(json!({ "variantKey": version }));
    let member = Own(visit.member.clone());
    written_by(welcome_experiments::ship(visit.engine(), member, id, sent)).await
}

async fn test_in(request: &Page) -> Result<Value, Failure> {
    let form = sent_form::<ExperimentDetails>(request, ExperimentDetails::NAME).await?;
    Ok(form.body(&everything_in(request)))
}
