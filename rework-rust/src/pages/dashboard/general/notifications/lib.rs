//! `/dashboard/{guild_id}/notifications`: the member's inbox, all their servers
//! together.
mod bell;
mod filters;
mod member_servers;
mod notification;
mod routes;
pub mod writes;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame::Inbox,
    visit::member_visit::{Visit, render_page},
};
use filters::{Choice, Filters, GuildNames, category_choices};
use member_notifications::{InboxQuery, read_inbox};
use member_servers::read_servers;
use notification::{Decision, Notification};
use tools::{
    forms::htmx_forms::is_from_htmx,
    page::{filter_links::CountedFilter, page_links::link_to},
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/general/notifications.html";

/// What its filters and its buttons change, for htmx.
const PART: &str = "pages/dashboard/general/_notifications_content.html";

const PATH: &str = "/notifications";

const UNREAD: &str = "unread";

const ARCHIVED: &str = "archived";

const TEXTS: &[&str] = &[
    "nav_inbox",
    "notif_mark_all_read",
    "ntf_archive",
    "ntf_delete",
    "ntf_empty_desc",
    "ntf_empty_title",
    "ntf_filter_category",
    "ntf_filter_server",
    "ntf_load_more",
    "ntf_mark_read",
    "ntf_mark_unread",
    "ntf_open",
    "ntf_page_desc",
    "ntf_qa_approve",
    "ntf_qa_reject",
    "ntf_settings",
    "ntf_unarchive",
];

/// What `pages/dashboard/general/notifications.html` shows.
#[derive(Serialize)]
struct NotificationsPage {
    /// The bell of the top bar, which comes with it alone.
    bell: Option<Inbox>,
    here: String,
    has_unread: bool,
    tabs: Vec<CountedFilter>,
    /// The filters picked, empty for all.
    status: &'static str,
    guild: String,
    category: String,
    guilds: Vec<Choice>,
    categories: Vec<Choice>,
    notifications: Vec<Notification>,
    /// The address of the following ones.
    next: Option<String>,
    settings: String,
    text: &'static Texts,
}

pub async fn notifications(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<InboxQuery>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, &asked).await
}

async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &InboxQuery,
) -> Result<Response, Failure> {
    let inbox = async {
        read_inbox(&engine.db, &visit.member.session.user_id, asked)
            .await
            .map_err(Failure::from)
    };
    let zone = async { visit.timezone(engine).await.map_err(Failure::from) };
    let servers = read_servers(engine, visit, &request.headers);
    let (servers, inbox, zone) = tokio::try_join!(servers, inbox, zone)?;
    let Some((shell, servers)) = servers else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };

    let names = GuildNames::for_inbox(&servers, &inbox.notifications).await;
    let filters = Filters::picked(asked);
    let is_part = is_from_htmx(&request.headers);
    let page = NotificationsPage {
        bell: is_part.then(|| servers.bell()),
        here: link_to(&servers.guild_id, PATH),
        has_unread: !servers.unread.is_empty(),
        tabs: filters.tabs(&servers),
        status: filters.status,
        guild: filters.guild.unwrap_or_default().to_string(),
        category: filters.category.unwrap_or_default().to_string(),
        guilds: names.choices(filters.guild),
        categories: category_choices(),
        next: inbox
            .next
            .map(|cursor| format!("{}&cursor={cursor}", filters.address(&servers.guild_id))),
        notifications: inbox
            .notifications
            .into_iter()
            .map(|entry| Notification::of(entry, &names, &zone))
            .collect(),
        settings: link_to(&servers.guild_id, "/userSettings"),
        text: kept_texts(TEXTS),
    };
    let template = if is_part { PART } else { TEMPLATE };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "inbox",
        &page,
    ))
}
