//! `/dashboard/{guild_id}/news`: the articles the server publishes, as
//! `News.svelte` shows them to its staff; `?new=1` and `?edit={id}` open the
//! editor, and `/news/configs` the channel each category is announced in.
mod articles;
mod category_channels;
mod editor;
mod saved;
mod texts;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    prelude::*,
};

use self::{
    articles::Articles,
    category_channels::CategoryChannels,
    editor::Editor,
    saved::{Article, CategoryChannel},
};
use crate::guild::news;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::{
    common::response::Failure,
    discord::server,
    guild::channels,
    pages::dashboard::{
        layout::page_frame,
        shared::{
            measures::PageTab,
            member_visit::Visit,
            page_links::{link_to, query_of},
            translated_texts::{Texts, text, texts},
        },
    },
    settings::SETTINGS,
};

const TEMPLATE: &str = "pages/dashboard/communication/news.html";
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

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    new: Option<String>,
    edit: Option<String>,
}

/// What `pages/dashboard/communication/news.html` shows.
#[derive(Serialize)]
struct NewsPage {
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
    text: Texts,
}

pub async fn news(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let tab = in_path.ok().and_then(|Path(InPath { tab })| tab);
    let shows_channels = tab.as_deref() == Some(CHANNELS_TAB);
    let (shell, articles, zone) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_answer::<Vec<Article>>(news::read(visit.engine(), visit.member.clone())),
        visit.timezone(&engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let may_edit = state.may_moderate(MODULE) || visit.member.access.can_moderate();
    let here = link_to(id, PATH);
    let api = format!("/api/dashboard/guilds/{id}{PATH}");
    // The news of a network are those of its main server.
    let first = articles.as_ref().and_then(|articles| articles.first());
    let news_server = first.map_or(id, |article| article.guild_id.as_str());
    let feed = format!("{}/api/public/rss/{news_server}", SETTINGS.dashboard_url);
    let public_page = format!("{}/{news_server}{PATH}", SETTINGS.dashboard_url);

    let edited = asked.edit.as_deref().and_then(|id| {
        let articles = articles.as_deref().unwrap_or_default();
        articles.iter().find(|article| article.id == id)
    });
    let writes = may_edit && (asked.new.is_some() || edited.is_some());
    let editor = writes.then(|| Editor::of(edited, &api));
    let category_channels = if shows_channels && editor.is_none() {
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
        Some(CategoryChannels::of(
            &saved, &channels, may_edit, &feed, &api,
        ))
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
            .as_deref()
            .filter(|_| editor.is_none() && !shows_channels)
            .map(|articles| Articles::of(articles, may_edit, &here, &api, &zone)),
        here,
        feed,
        public_page,
        editor,
        shows_channels,
        category_channels,
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "news", &page).await)
}
