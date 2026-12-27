//! `/dashboard/{guild_id}/news`: the articles the server publishes, as
//! `News.svelte` shows them to its staff; `?new=1` and `?edit={id}` open the
//! editor, and `/news/configs` the channel each category is announced in.
mod articles;
mod category_channels;
mod editor;
mod routes;
mod saved;
mod texts;
mod writes;

pub use routes::routes;
use runique::{http::request::Request as Page, prelude::*};

pub use self::writes::{change_article, create_article, link_category, unlink_category};
use self::{
    articles::Articles,
    category_channels::CategoryChannels,
    editor::Editor,
    saved::{Article, CategoryChannel},
};
use base_discord::server_content::channel_lists as channels;
use base_discord::server_content::server;
use base_settings::SETTINGS;
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    visit::member_visit::{Visit, render_page},
};
use guild_news as news;
use tools::{
    answers::route_answers::read_answer,
    figures::measures::PageTab,
    forms::htmx_forms::is_from_htmx,
    page::page_links::{link_to, query_of},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/dashboard/communication/news.html";
/// What the tabs, the editor and the forms change, for htmx.
const PART: &str = "pages/dashboard/communication/_news_content.html";
const PATH: &str = "/news";
const MODULE: &str = "news";
const CHANNELS_TAB: &str = "configs";

/// The categories the page proposes; any other may be written.
const CATEGORIES: [&str; 5] = [
    "news_cat_update",
    "news_cat_patch",
    "news_cat_announcement",
    "news_cat_blog",
    "news_cat_staff",
];

/// The article being written, if any.
#[derive(Default)]
struct Asked {
    is_new: bool,
    edit: Option<String>,
}

/// What `pages/dashboard/communication/news.html` shows, and its part.
#[derive(Serialize)]
struct NewsPage {
    is_off: bool,
    module: PageModule,
    may_edit: bool,
    tabs: Vec<PageTab>,
    /// The list, where the editor leads back.
    here: String,
    new_href: String,
    categories: Vec<String>,
    feed: String,
    public_page: String,
    /// One of the three, by what the address asks.
    editor: Option<Editor>,
    /// `None` on its tab when the bot doesn't give the articles.
    articles: Option<Articles>,
    shows_channels: bool,
    category_channels: Option<CategoryChannels>,
    text: &'static Texts,
}

pub async fn news(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = request.get_path("tab").unwrap_or_default().to_string();
    let asked = Asked {
        is_new: request.get_query("new").is_some(),
        edit: request.get_query("edit").map(str::to_string),
    };
    show(&engine, &visit, request, &tab, &asked).await
}

/// The page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: &str,
    asked: &Asked,
) -> Result<Response, Failure> {
    let shows_channels = tab == CHANNELS_TAB;
    let (shell, articles, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<Vec<Article>>(news::read(visit.engine(), visit.member.clone())),
        visit.timezone(engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let articles = articles.filter(|_| !is_off);
    let may_edit = !is_off && (state.may_moderate(MODULE) || visit.member.access.can_moderate());
    let here = link_to(id, PATH);
    // The news of a network are those of its main server.
    let first = articles.as_ref().and_then(|articles| articles.first());
    let news_server = first.map_or(id, |article| article.guild_id.as_str());
    let feed = format!("{}/api/public/rss/{news_server}", SETTINGS.dashboard_url);
    let public_page = format!("{}/{news_server}{PATH}", SETTINGS.dashboard_url);

    let edited = asked.edit.as_deref().and_then(|id| {
        let articles = articles.as_deref().unwrap_or_default();
        articles.iter().find(|article| article.id == id)
    });
    let writes = may_edit && (asked.is_new || edited.is_some());
    let editor = writes.then(|| Editor::of(edited, &here));
    let category_channels = if shows_channels && editor.is_none() && !is_off {
        let (saved, server) = tokio::join!(
            read_answer::<Vec<CategoryChannel>>(news::read_category_channels(
                visit.engine(),
                visit.member.clone()
            )),
            server::server(id),
        );
        let server = server.ok();
        let server = server.as_ref().and_then(|server| server.as_ref().as_ref());
        let channels = server.map(channels::writable).unwrap_or_default();
        let saved = saved.unwrap_or_default();
        Some(CategoryChannels::of(saved, &channels, may_edit, &feed))
    } else {
        None
    };
    let tab = |label: &str, icon, path: &str, active| PageTab {
        label: text(label),
        icon,
        href: link_to(id, path),
        active,
    };
    let page = NewsPage {
        is_off,
        module: PageModule::of(&state, id, MODULE, PATH),
        may_edit,
        tabs: vec![
            tab("news_tab_articles", "rss", PATH, !shows_channels),
            tab(
                "news_tab_configs",
                "settings",
                "/news/configs",
                shows_channels,
            ),
        ],
        new_href: format!("{here}{}", query_of(&[("new", "1")])),
        categories: CATEGORIES.map(text).to_vec(),
        articles: articles
            .filter(|_| editor.is_none() && !shows_channels)
            .map(|articles| Articles::of(articles, may_edit, &here, &zone)),
        here,
        feed,
        public_page,
        editor,
        shows_channels,
        category_channels,
        text: kept_texts(texts::TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "news", &page))
}
