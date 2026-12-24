//! What the page changes. The bot writes the messages and the roles given alone, as it
//! keeps these in memory; the tests are written by `guild::welcome_experiments`. The
//! thread has its own forms in `thread_writes.rs`.
use runique::{
    axum::extract::RawQuery,
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::{
    OTHER_PATH, PATH, Tab,
    experiments::{VariantFields, new_variant},
    show, texts,
};
use crate::{
    common::{request::JsonBody, response::Failure},
    formulaires::{
        welcome_experiments::ExperimentDetails,
        welcome_messages::{
            ArrivalMessage, AutoRolesSettings, BoostMessage, DepartureMessage, ThreadSettings,
            free_row,
        },
    },
    guild::{access::Own, raid_protection::settings as protection, welcome_experiments},
    pages::dashboard::{
        communication::answers::{ask_bot, written_by},
        shared::{
            htmx_forms::{
                check_action, is_from_htmx, moved_to, refused, saying, telling_in_page, why_refused,
            },
            member_visit::{OwnVisit, Visit, render_page},
            opened_page::OpenedPage,
            route_answers::path_with,
            translated_texts::{Texts, text, texts as texts_of},
        },
    },
};

const VERSION: &str = "pages/dashboard/communication/_welcome_test_version.html";
const MESSAGES: &str = "/announcement";

/// The query of the page: the test whose results are open.
#[derive(Default, Deserialize)]
struct Opened {
    results: Option<String>,
}

/// A version added to a test.
#[derive(Serialize)]
struct NewVersion {
    variant: VariantFields,
    text: Texts,
}

/// `POST /announcement/{tab}/save`: `arrival`, `leave`, `boost`, `autoroles` or
/// `thread`.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = match request.get_path("tab") {
        Some("arrival") => Tab::Arrival,
        other => match Tab::named(other) {
            Tab::Arrival | Tab::Experiments => return Ok(StatusCode::NOT_FOUND.into_response()),
            tab => tab,
        },
    };
    let written = match tab {
        Tab::Departure => match sent::<DepartureMessage>(&request, DepartureMessage::NAME).await {
            Ok(form) => save_messages(&visit, form.body()).await,
            Err(failure) => Err(failure),
        },
        Tab::Boost => match sent::<BoostMessage>(&request, BoostMessage::NAME).await {
            Ok(form) => save_messages(&visit, form.body()).await,
            Err(failure) => Err(failure),
        },
        Tab::AutoRoles => {
            match sent::<AutoRolesSettings>(&request, AutoRolesSettings::NAME).await {
                Ok(form) => save_roles(&engine, &visit, &form).await,
                Err(failure) => Err(failure),
            }
        }
        Tab::Thread => match sent::<ThreadSettings>(&request, ThreadSettings::NAME).await {
            Ok(form) => ask_bot(&visit, Method::PATCH, "/welcome-thread", &form.body()).await,
            Err(failure) => Err(failure),
        },
        _ => match sent::<ArrivalMessage>(&request, ArrivalMessage::NAME).await {
            Ok(form) => save_messages(&visit, form.body()).await,
            Err(failure) => Err(failure),
        },
    };
    let said = if tab == Tab::Thread {
        "announcements_thread_config_saved_success"
    } else {
        "announcements_config_saved_success"
    };
    answer(&engine, &visit, request, tab, written, said).await
}

/// `POST /announcement/autoroles/rescan`: the bot passes every member again.
pub async fn rescan_roles(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = format!("{MESSAGES}/autorole-rescan");
    let written = ask_bot(&visit, Method::POST, &path, &json!({})).await;
    let said = "announcements_autorole_rescan_done";
    if !is_from_htmx(&request.headers) {
        return answer(&engine, &visit, request, Tab::AutoRoles, written, said).await;
    }
    // Nothing of the page changes: what is being written in it stays.
    written?;
    let nothing = StatusCode::NO_CONTENT.into_response();
    Ok(telling_in_page(nothing, &text(said), &[]))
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
    answer(&engine, &visit, request, tab, written, "wx_saved").await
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
    answer(&engine, &visit, request, tab, written, said).await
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
    answer(&engine, &visit, request, tab, written, "wx_shipped").await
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
        text: texts_of(texts::TEXTS),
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
    let form = sent::<ExperimentDetails>(request, ExperimentDetails::NAME).await?;
    Ok(form.body(&everything_in(request)))
}

async fn save_messages(visit: &Visit, sent: Map<String, Value>) -> Result<Value, Failure> {
    ask_bot(visit, Method::PATCH, MESSAGES, &Value::Object(sent)).await
}

/// The role of the tag is written in the protection of the server too, which reads its
/// own. A member who can't set the protection saves the rest all the same.
async fn save_roles(
    engine: &AEngine,
    visit: &Visit,
    form: &AutoRolesSettings,
) -> Result<Value, Failure> {
    let written = save_messages(visit, form.body()).await?;
    let member = &visit.member;
    if protection::check_write(&engine.db, member).await.is_ok()
        && protection::change(engine, member, form.for_protection())
            .await
            .is_err()
    {
        tracing::warn!(
            guild_id = visit.guild_id(),
            "rôle du tag non recopié dans la protection du serveur"
        );
    }
    Ok(written)
}

/// The form of the page, or why it is refused.
pub(super) async fn sent<T: RuniqueForm>(request: &Page, name: &'static str) -> Result<T, Failure> {
    let form = request.form::<T>(name);
    match ValidationForm::try_form(form, request).await {
        Ok(form) => Ok(form.into_form()),
        Err(form) => Err(why_refused(form.forms())),
    }
}

/// Every field sent, for the rows a form has as many of as wanted.
pub(super) fn everything_in(request: &Page) -> StrMap {
    request.prisme.checked_data().cloned().unwrap_or_default()
}

/// What a notification says beside the page, which says `said`; the tests are only told
/// in a notification.
fn notified(said: &str) -> Option<&'static str> {
    Some(match said {
        "announcements_config_saved_success" => "api_ok_update_welcome_config",
        "announcements_thread_config_saved_success" => "api_ok_update_welcome_thread_config",
        "announcements_thread_sequence_saved_success" => "api_ok_update_welcome_thread_steps",
        "announcements_thread_pages_saved_success" => "api_ok_update_welcome_thread_pages",
        _ => return None,
    })
}

/// The tab the form was sent from, which says `said`; or why it was refused, what is
/// written staying there.
pub(super) async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: Tab,
    written: Result<Value, Failure>,
    said: &str,
) -> Result<Response, Failure> {
    let was_removed = request.get_path("deed") == Some("remove");
    let (base, opened) = opened_at(visit, &request);
    if let Err(failure) = written {
        return Ok(refused(&request, failure, &opened.address()).await);
    }
    let (said, notified) = (text(said), notified(said));
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, &said).await);
    }
    let Opened { results } = opened.asked();
    // The results of the test removed close with it.
    let removed = request.get_path("test_id").filter(|_| was_removed);
    let closes = removed.is_some() && results.as_deref() == removed;
    let results = results.filter(|_| !closes);
    let page = show(base, engine, visit, request, tab, results.as_deref()).await?;
    let page = match notified {
        Some(notified) => telling_in_page(page, &said, &[text(notified)]),
        None => saying(page, &said),
    };
    if closes {
        let list = opened.address();
        let list = list.split('?').next().unwrap_or_default();
        return Ok(moved_to(page, list));
    }
    Ok(page)
}

/// Which of its two addresses the page is opened at.
fn opened_at(visit: &Visit, request: &Page) -> (&'static str, OpenedPage) {
    let path = if is_opened_at(request, OTHER_PATH) {
        OTHER_PATH
    } else {
        PATH
    };
    (path, OpenedPage::of(visit, request, path))
}

fn is_opened_at(request: &Page, path: &str) -> bool {
    let address = ["hx-current-url", "referer"]
        .iter()
        .find_map(|name| request.headers.get(*name)?.to_str().ok());
    let address = address.and_then(|address| address.parse::<runique::axum::http::Uri>().ok());
    // `/dashboard/{guild_id}/welcome/…`
    address.is_some_and(|address| {
        address.path().split('/').nth(3) == Some(path.trim_start_matches('/'))
    })
}
