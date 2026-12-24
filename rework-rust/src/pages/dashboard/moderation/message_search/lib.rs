//! `/dashboard/{guild_id}/message-search`: the messages the bot recorded, and
//! what it records. The search is in the address.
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

use base::common::{web::response::Failure, writing::format::is_discord_id};
use guild_message_logs::{self as message_logs, Search, formulaires::RecordingSettings};
use page_texts::TEXTS;
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        figures::measures::PageTab,
        forms::{
            form_choices,
            htmx_forms::{check_action, is_from_htmx, refused, with_failure_message},
        },
        page::{
            member_visit::{OwnVisit, Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, text, text_with, texts},
    },
};
use recording::{
    Progress, SETTINGS, Settings, recording, save_settings, settings_address, settings_form,
    switch_recording,
};
use search_form::{FEW_MESSAGES, Form, PAGE_SIZE, address_of, search};
use urlencoding::encode;

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/moderation/message_search.html";

/// What the tabs, the filters and the buttons change, for htmx.
const PART: &str = "pages/dashboard/moderation/_message_search_content.html";

const PATH: &str = "/message-search";

#[derive(Default, Deserialize)]
pub struct AskedTab {
    tab: Option<String>,
}

/// Under the names the API gives them.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Asked {
    q: String,
    channel_id: String,
    author_id: String,
    is_bot: String,
    order: String,
    has_attachment: Option<String>,
    include_deleted: Option<String>,
    offset: Option<u32>,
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
    text: Texts,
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
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    in_settings: bool,
    asked: Asked,
    sent: Option<RecordingSettings>,
) -> Result<Response, Failure> {
    let may_manage = visit.member.access.can_manage_settings();
    let (shell, recording, zone, places) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        recording(engine, visit),
        visit.timezone(engine),
        async {
            form_choices::writable_channels(visit)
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
        text: texts(TEXTS),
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
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "search", &page))
}

impl Asked {
    fn search(&self, offset: u32) -> Search {
        let id = |id: &str| {
            let id = Some(id.trim()).filter(|id| is_discord_id(id));
            id.unwrap_or_default().to_string()
        };
        let checked = |box_: &Option<String>| box_.as_ref().map_or("", |_| "true").to_string();
        Search {
            q: self.q.clone(),
            channel_id: id(&self.channel_id),
            author_id: id(&self.author_id),
            is_bot: self.is_bot.clone(),
            has_attachment: checked(&self.has_attachment),
            include_deleted: checked(&self.include_deleted),
            order: self.order.clone(),
            limit: PAGE_SIZE.to_string(),
            offset: offset.to_string(),
            ..Default::default()
        }
    }

    /// The page's own address, after its `?`: the search, and how far it is.
    fn here(&self) -> String {
        let offset = self.offset.filter(|offset| *offset > 0);
        let offset = offset.map(|offset| format!("offset={offset}"));
        format!("{}{}", self.query(), offset.unwrap_or_default())
    }

    /// The search in the page's own address: `q=…&`.
    fn query(&self) -> String {
        let mut query = String::new();
        let mut add = |name: &str, value: &str| {
            if !value.is_empty() {
                query.push_str(&format!("{name}={}&", encode(value)));
            }
        };
        add("q", self.q.trim());
        for (name, id) in [
            ("channelId", self.channel_id.trim()),
            ("authorId", self.author_id.trim()),
        ] {
            add(name, if is_discord_id(id) { id } else { "" });
        }
        add("isBot", &self.is_bot);
        add("order", &self.order);
        for (name, box_) in [
            ("hasAttachment", &self.has_attachment),
            ("includeDeleted", &self.include_deleted),
        ] {
            add(name, box_.as_ref().map_or("", |_| "true"));
        }
        query
    }

    fn filters(&self) -> usize {
        [
            !self.channel_id.is_empty(),
            !self.author_id.trim().is_empty(),
            !self.is_bot.is_empty(),
            !self.order.is_empty(),
            self.has_attachment.is_some(),
            self.include_deleted.is_some(),
        ]
        .into_iter()
        .filter(|used| *used)
        .count()
    }
}
