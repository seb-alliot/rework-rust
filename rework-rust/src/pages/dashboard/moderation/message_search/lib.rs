//! `/dashboard/{guild_id}/message-search`: the messages the bot recorded, and
//! what it records. The search is in the address.
mod asked;
mod bot_answers;
mod page_texts;
mod recording;
mod routes;
mod search_form;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
    success,
};

use asked::Asked;
use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame,
    visit::{
        member_visit::{OwnVisit, Visit, render_page},
        server_choices,
    },
};
use guild_message_logs::{self as message_logs, formulaires::RecordingSettings};
use page_texts::TEXTS;
use recording::{
    Progress, SETTINGS, Settings, recording, save_settings, settings_address, settings_form,
    switch_cache, switch_recording,
};
use search_form::{FEW_MESSAGES, Form, address_of, search};
use tools::{
    figures::measures::PageTab,
    forms::htmx_forms::{check_action, is_from_htmx, refused, with_failure_message},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/moderation/message_search.html";

/// What the tabs, the filters and the buttons change, for htmx.
const PART: &str = "pages/dashboard/moderation/_message_search_content.html";

const PATH: &str = "/message-search";

#[derive(Default, Deserialize)]
pub struct AskedTab {
    tab: Option<String>,
}

/// What `pages/dashboard/moderation/message_search.html` shows.
#[derive(Serialize)]
struct SearchPage {
    may_manage: bool,
    address: String,
    /// The page as it is shown, and what its buttons add to their address.
    here: String,
    query: String,
    tabs: Vec<PageTab>,
    /// `false` when it is closed to the member.
    is_answered: bool,
    is_on: bool,
    is_empty: bool,
    has_few: bool,
    indexing: Option<Progress>,
    failure: Option<String>,
    form: Option<Form>,
    settings: Option<Settings>,
    text: &'static Texts,
}

pub async fn message_search(
    Extension(engine): Extension<AEngine>,
    tab: Result<Path<AskedTab>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let in_settings = match tab.ok().and_then(|Path(AskedTab { tab })| tab).as_deref() {
        None => false,
        Some(SETTINGS) if visit.member.access.can_manage_settings() => true,
        Some(_) => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, in_settings, asked, None).await
}

/// `POST /message-search/messages/{message_log_id}/delete`
pub async fn delete_message(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let id = request.get_path("message_log_id").unwrap_or_default();
    let deleted = match check_action(&request).await {
        Ok(()) => message_logs::delete(&engine, &visit.member, id).await,
        refusal => refusal,
    };
    if let Err(why) = deleted {
        let page = address_of(visit.guild_id(), false, &asked);
        return Ok(refused(&request, why, &page).await);
    }
    show_page_again(&engine, &visit, request, false, asked, None).await
}

/// The page once a button changed something: `said`, if any, says what.
async fn show_page_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    in_settings: bool,
    asked: Asked,
    said: Option<&str>,
) -> Result<Response, Failure> {
    let said = said.map(text);
    if !is_from_htmx(&request.headers) {
        if let Some(said) = said {
            success!(request.notices => said);
        }
        let page = address_of(visit.guild_id(), in_settings, &asked);
        return Ok(Redirect::to(&page).into_response());
    }
    let part = show(engine, visit, request, in_settings, asked, None).await?;
    Ok(match said {
        Some(said) => with_failure_message(part, &said),
        None => part,
    })
}

/// The page, or its part for htmx. `sent`: the settings as they were sent.
fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    in_settings: bool,
    asked: Asked,
    sent: Option<RecordingSettings>,
) -> impl Future<Output = Result<Response, Failure>> {
    Box::pin(async move {
        let may_manage = visit.member.access.can_manage_settings();
        let (shell, recording, zone, places) = tokio::join!(
            page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
            recording(engine, visit),
            visit.timezone(engine),
            async {
                server_choices::writable_channels(visit)
                    .await
                    .unwrap_or_default()
            },
        );
        let Some((shell, _)) = shell? else {
            return Ok(StatusCode::NOT_FOUND.into_response());
        };
        let (zone, recording) = (zone?, recording?);
        let id = visit.guild_id();
        let mut page = SearchPage {
            may_manage,
            address: link_to(id, PATH),
            here: address_of(id, in_settings, &asked),
            query: asked.here(),
            tabs: Vec::new(),
            is_answered: recording.is_some(),
            is_on: false,
            is_empty: false,
            has_few: false,
            indexing: None,
            failure: None,
            form: None,
            settings: None,
            text: kept_texts(TEXTS),
        };
        if may_manage {
            let tab = |href, label, active| PageTab {
                label: text(label),
                icon: "",
                href,
                active,
            };
            page.tabs = vec![
                tab(link_to(id, PATH), "ms_tab_search", !in_settings),
                tab(settings_address(id), "ms_tab_settings", in_settings),
            ];
        }
        if let Some(recording) = recording {
            page.is_on = recording.enabled;
            page.is_empty = recording.total == 0;
            page.has_few = recording.total < FEW_MESSAGES;
            page.indexing = recording.progress();
            page.failure = recording
                .status
                .as_ref()
                .filter(|status| status.status == "FAILED")
                .map(|status| {
                    let error = status.error.as_deref().unwrap_or_default();
                    text_with("ms_indexing_error", &[("error", error)])
                });
            if in_settings {
                let form = match sent {
                    Some(form) => form,
                    None => settings_form(&request, visit).await?,
                };
                page.settings = Some(recording.settings(form, settings_address(id)));
            } else {
                let form = search(engine, visit, asked, &places, &page.address, &zone);
                page.form = Some(form.await?);
            }
        }
        let template = if shell.is_some() { TEMPLATE } else { PART };
        Ok(render_page(
            request,
            template,
            shell.as_ref(),
            "search",
            &page,
        ))
    })
}
