//! What the forms and the buttons of the page write. The bot keeps what it changes
//! on Discord, and checks it; the rest is written here.
mod configurations;
mod features;
mod open_channels;
mod rules_and_panels;

use runique::{
    axum::{extract::rejection::QueryRejection, http::Method},
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value},
        *,
    },
};

use super::{Asked, Tab, said_by_the_bot, show};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use forms_channels_management::SentSettings;
use guild_channels::threads::thread_drafts::{self, Making};
use tools::{
    answers::refusal_texts::refused_saying,
    forms::htmx_forms::{is_from_htmx, moved_to, refused, why_refused, with_failure_message},
    writing::translated_texts::text,
};

pub use configurations::save_settings;
pub use features::{change_channel, change_pinned, scan_history};
pub use open_channels::change_open_channel;
pub use rules_and_panels::{change_panel, change_rules, save_panel, save_rules};

type Settings = Map<String, Value>;

type Queried = Result<Query<Asked>, QueryRejection>;

pub(super) fn in_path(request: &Page, name: &str) -> String {
    request.get_path(name).unwrap_or_default().to_string()
}

/// Drops the draft that was just saved. It is saved all the same when that fails: the
/// draft goes by itself within the hour.
async fn forget_saved(engine: &AEngine, visit: &Visit, making: Making, id: &str) {
    if thread_drafts::forget(engine, &visit.member, making, id)
        .await
        .is_err()
    {
        tracing::warn!(id, "brouillon enregistré, mais pas effacé");
    }
}

/// The id of what was just made, as the answer gives it.
fn id_in(answer: &Value, made: &str) -> Option<String> {
    answer[made]["id"].as_str().map(str::to_string)
}

/// The form `name`, once accepted.
async fn sent_form<T: RuniqueForm>(request: &Page, name: &'static str) -> Result<T, Failure> {
    let sent = sent_or_why(request, name).await;
    sent.map_err(|(_, failure)| failure)
}

/// The same; refused, it comes with why.
pub(super) async fn sent_or_why<T: RuniqueForm>(
    request: &Page,
    name: &'static str,
) -> Result<T, (T, Failure)> {
    match ValidationForm::try_form(request.form::<T>(name), request).await {
        Ok(form) => Ok(form.into_form()),
        Err(form) => {
            let failure = why_refused(form.forms());
            Err((form, failure))
        }
    }
}

/// The settings of a tab: those whose name starts as its own do. It changes no other.
async fn own_settings(request: &Page, start: &str) -> Result<Value, Failure> {
    let mut settings = sent_settings(request).await?;
    settings.retain(|name, _| name.starts_with(start));
    Ok(Value::Object(settings))
}

pub(super) async fn sent_settings(request: &Page) -> Result<Settings, Failure> {
    let form = sent_form::<SentSettings>(request, SentSettings::NAME).await?;
    Ok(form.settings())
}

/// Has the bot do it.
pub(super) async fn ask(
    visit: &Visit,
    method: Method,
    path: &str,
    body: Value,
) -> Result<Value, Failure> {
    let answer = visit.send_to_bot(method, path, &body).await;
    answer.map_err(|refusal| refused_saying(refusal, said_by_the_bot::refusal_text))
}

/// `name`, a text, without drawing anything again.
fn say_without_redrawing(request: &Page, visit: &Visit, tab: Tab, name: &str) -> Response {
    if is_from_htmx(&request.headers) {
        return with_failure_message(StatusCode::NO_CONTENT.into_response(), &text(name));
    }
    Redirect::to(&Asked::default().address(visit.guild_id(), tab)).into_response()
}

pub(super) async fn back_to_threads(
    visit: &Visit,
    request: &Page,
    asked: &Asked,
    failure: Failure,
) -> Response {
    let back = asked.address(visit.guild_id(), Tab::AutoThread);
    refused(request, failure, &back).await
}

/// The tab of the threads, at another address when it `shows_others`.
pub(super) async fn show_threads(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
    shows_others: bool,
    tell: impl FnOnce(Response) -> Response,
) -> Result<Response, Failure> {
    let address = asked.address(visit.guild_id(), Tab::AutoThread);
    finish(engine, visit, request, Tab::AutoThread, asked, |part| {
        tell(if shows_others {
            moved_to(part, &address)
        } else {
            part
        })
    })
    .await
}

/// `tab` as it is then. `tell` adds what the page says.
pub(super) async fn finish(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: Tab,
    asked: &Asked,
    tell: impl FnOnce(Response) -> Response,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        let address = asked.address(visit.guild_id(), tab);
        return Ok(Redirect::to(&address).into_response());
    }
    Ok(tell(
        Box::pin(show(engine, visit, request, tab, asked)).await?,
    ))
}
