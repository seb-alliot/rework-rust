//! `/dashboard/{guild_id}/site/{tab}`, as `Site.svelte`: the community site of
//! the server. Without a site, it is composed from the server, or made from a
//! template when that fails; with one, five tabs: overview and traffic,
//! content, appearance and menu, growth, settings.
//!
//! The old addresses of the tabs still open: `/site/wiki`, `/site/blog` and
//! `/site/commentaires` the content on that view, `/site/menu` the appearance.
mod appearance;
mod content;
mod gallery;
mod growth;
mod overview;
pub mod page_editor;
pub(in crate::pages) mod reasons;
pub(crate) mod saved;
mod settings;
mod texts;
mod themes;
pub(crate) mod traffic;
mod writes;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

pub use self::writes::{
    add_category, add_page, add_vote_site, change_agent, change_category, change_comment,
    change_page, change_state, change_template, change_topic, change_vote_site, compose, create,
    delete_image, delete_post, new_menu_entry, order_categories, order_pages, order_vote_sites,
    run_automatic, save_automatic, save_look, save_menu, save_profile, save_settings,
    settle_category, settle_template, settle_vote_site, share_template,
};
use self::{
    appearance::Appearance,
    content::Content,
    gallery::{Gallery, TemplatesAnswer},
    growth::Growth,
    overview::Overview,
    saved::{
        AnalyticsAnswer, AssetsAnswer, CatalogAnswer, CommentsAnswer, ForumAnswer, Rights,
        SiteState, StaffProfileAnswer, VotesAnswer,
    },
    settings::Settings,
};
use crate::common::response::Failure;
use crate::guild::community_site::{
    SiteMember, comments, images, staff_profile, state as site_state, visits,
};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        htmx_forms::is_from_htmx,
        measures::PageTab,
        member_visit::{Visit, render_page},
        page_links::link_to,
        route_answers::read_answer,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/community/site.html";
/// What the tabs and the forms change: alone when htmx asks.
const PART: &str = "pages/dashboard/community/_site_content.html";
const PATH: &str = "/site";
const MODULE: &str = "site";

/// The first is at the address of the page itself.
const TABS: [(&str, &str, &str); 5] = [
    ("apercu", "ste_tab_overview", "layout"),
    ("contenu", "ste_tab_content", "file-text"),
    ("apparence", "ste_tab_appearance", "palette"),
    ("croissance", "ste_tab_growth", "trending-up"),
    ("reglages", "ste_tab_settings", "settings"),
];

/// The tabs of before, and the one that holds them now.
const OLD_TABS: [(&str, &str); 8] = [
    ("pages", "contenu"),
    ("wiki", "contenu"),
    ("blog", "contenu"),
    ("commentaires", "contenu"),
    ("menu", "apparence"),
    ("votes", "croissance"),
    ("forum", "croissance"),
    ("frequentation", "apercu"),
];

/// A kind of community and the theme its site starts with, as the bot's
/// `siteTemplates.ts`: key, label, description, icon, accent of the theme.
const KINDS: [(&str, &str, &str, &str, &str); 6] = [
    (
        "general",
        "ste_tpl_general",
        "ste_tpl_general_desc",
        "message-circle",
        "#2f7de1",
    ),
    (
        "gaming",
        "ste_tpl_gaming",
        "ste_tpl_gaming_desc",
        "gamepad-2",
        "#f97316",
    ),
    ("rp", "ste_tpl_rp", "ste_tpl_rp_desc", "castle", "#c9973f"),
    (
        "esport",
        "ste_tpl_esport",
        "ste_tpl_esport_desc",
        "trophy",
        "#e5383b",
    ),
    (
        "etude",
        "ste_tpl_etude",
        "ste_tpl_etude_desc",
        "graduation-cap",
        "#2563eb",
    ),
    ("dev", "ste_tpl_dev", "ste_tpl_dev_desc", "code", "#f97316"),
];

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    /// The period of the traffic, in days.
    days: Option<String>,
    /// The curve of the traffic: `views` or `visitors`.
    metric: Option<String>,
    /// The pages searched in the content.
    q: Option<String>,
    /// The comments shown: `PENDING`, `VISIBLE` or `HIDDEN`.
    status: Option<String>,
    /// Opens the gallery of templates over the tab; `share` on its form that
    /// shares the site.
    gallery: Option<String>,
    /// The category and the search of the gallery.
    category: Option<String>,
    gq: Option<String>,
    /// The vote site, or the category of the forum, edited in a dialog: `new`
    /// or its id.
    vote: Option<String>,
    forum: Option<String>,
}

impl Asked {
    /// The templates of the gallery.
    fn of_gallery() -> Self {
        Self {
            gallery: Some("1".to_string()),
            ..Self::default()
        }
    }
}

/// The server has no site yet.
#[derive(Clone, Copy, PartialEq)]
enum Making {
    /// Kotbo composes it from the server.
    Composed,
    /// Composing it failed: the member makes it.
    ByHand,
}

/// What `pages/dashboard/community/site.html` shows.
#[derive(Serialize)]
struct SitePage {
    is_off: bool,
    modules: String,
    /// `missing`: the site can't be read; `composing`: the page asks the bot
    /// for a site made from the server; `wizard`: the member makes it; `none`:
    /// no site, and the member can't make one; `shown`.
    state: &'static str,
    api: String,
    /// Where the forms go.
    address: String,
    here: String,
    /// What to say when the bot refuses a write, by its code.
    reasons: String,
    tabs: Vec<PageTab>,
    tab: &'static str,
    site_url: Option<String>,
    /// The site's module is off: the site stays offline.
    is_unplugged: bool,
    /// Why Kotbo's team suspended the site.
    suspended: Option<String>,
    agent: Option<Agent>,
    wizard: Option<Wizard>,
    overview: Option<Overview>,
    content: Option<Content>,
    appearance: Option<Appearance>,
    growth: Option<Growth>,
    gallery: Option<Gallery>,
    settings: Option<Settings>,
    text: Texts,
}

/// What `site/agent_banner.js` needs to follow an MCP agent editing the site.
#[derive(Serialize)]
struct Agent {
    site_id: String,
    /// The clock of the server, whose times it says.
    zone: String,
    may_manage: bool,
    /// `{key}`, `{time}` and `{name}` are filled by the script.
    active: String,
    since: String,
    interrupted: String,
}

#[derive(Serialize)]
struct Wizard {
    slug: String,
    base_url: String,
    kinds: Vec<Kind>,
}

#[derive(Serialize)]
struct Kind {
    key: &'static str,
    label: String,
    description: String,
    icon: &'static str,
    accent: &'static str,
}

pub async fn site(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let in_path = in_path.ok().and_then(|Path(InPath { tab })| tab);
    let segment = in_path.unwrap_or_default();
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, &segment, &asked, Making::Composed).await
}

/// The tab of the page at `segment`, or its part for htmx; `making`: how a server
/// without a site gets one.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    segment: &str,
    asked: &Asked,
    making: Making,
) -> Result<Response, Failure> {
    let Some((shell, frame)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    let id = visit.guild_id();
    let api = format!("/api/site-admin/{id}");
    let page_address = link_to(id, PATH);
    let member = SiteMember::of(&engine.db, &visit.member).await?;
    let state = read_answer::<SiteState>(site_state::read(visit.engine(), member.clone())).await;
    let mut page = SitePage {
        is_off: false,
        modules: link_to(id, "/modules"),
        state: "missing",
        api: api.clone(),
        address: page_address.clone(),
        here: page_address.clone(),
        reasons: reasons::reasons(),
        tabs: Vec::new(),
        tab: "apercu",
        site_url: None,
        is_unplugged: false,
        suspended: None,
        agent: None,
        wizard: None,
        overview: None,
        content: None,
        appearance: None,
        growth: None,
        gallery: None,
        settings: None,
        text: texts(texts::TEXTS),
    };
    let Some(state) = state else {
        page.is_off = frame.is_off(MODULE);
        return Ok(render_page(request, template, shell, "site", &page));
    };
    let Some(site) = &state.site else {
        page.state = if !state.rights.manage {
            "none"
        } else if making == Making::ByHand {
            page.wizard = Some(wizard(&state));
            "wizard"
        } else {
            "composing"
        };
        return Ok(render_page(request, template, shell, "site", &page));
    };
    let tab = shown_tab(segment, &state);
    let zone = visit.timezone(engine).await?;
    page.state = "shown";
    page.tab = tab;
    page.here = if tab == TABS[0].0 {
        page_address.clone()
    } else {
        format!("{page_address}/{tab}")
    };
    page.tabs = TABS
        .iter()
        .filter(|(each, ..)| is_open(each, &state))
        .map(|(each, label, icon)| PageTab {
            label: text(label),
            icon,
            href: if *each == TABS[0].0 {
                page_address.clone()
            } else {
                format!("{page_address}/{each}")
            },
            active: *each == tab,
        })
        .collect();
    page.site_url = Some(format!("{}{}", state.base_url, site.slug));
    page.is_unplugged = !state.modules.site;
    page.suspended = site.suspended_at.as_ref().map(|_| {
        site.suspended_reason
            .clone()
            .unwrap_or_else(|| text("ste_suspended_desc"))
    });
    page.agent = Some(Agent {
        site_id: site.id.clone(),
        zone: zone.name().to_string(),
        may_manage: state.rights.manage,
        active: text_with("ste_agent_active_title", &[("key", "{key}")]),
        since: text_with("ste_agent_active_since", &[("time", "{time}")]),
        interrupted: text_with(
            "ste_agent_interrupted",
            &[("name", "{name}"), ("time", "{time}")],
        ),
    });
    if tab == "apercu" {
        let days = asked
            .days
            .as_deref()
            .filter(|days| traffic::PERIODS.contains(days))
            .unwrap_or(traffic::DEFAULT_PERIOD);
        let metric = match asked.metric.as_deref() {
            Some("visitors") => "visitors",
            _ => "views",
        };
        let (profile, report) = tokio::join!(
            read_answer::<StaffProfileAnswer>(staff_profile::read(visit.engine(), member.clone())),
            async {
                if state.rights.view_stats {
                    let over = Query(visits::Asked::over(days));
                    let asked = visits::read(visit.engine(), member.clone(), over);
                    read_answer::<AnalyticsAnswer>(asked).await
                } else {
                    None
                }
            }
        );
        let profile = profile.map(|answer| answer.profile);
        page.overview = overview::overview(&state, id, profile, &zone);
        if let (Some(overview), Some(answer)) = (&mut page.overview, report) {
            overview.traffic = Some(traffic::traffic(&answer.report, &page.here, days, metric));
        }
    }
    if tab == "contenu"
        && let Some(view) = content::view_of(segment, &state)
    {
        let asked_of = content::Asked {
            search: asked.q.as_deref().unwrap_or_default(),
            guild_id: id,
            zone: &zone,
        };
        let mut shown = content::content(&state, view, &asked_of);
        if view == "commentaires" {
            let status = content::COMMENT_STATUSES
                .iter()
                .map(|(status, _)| *status)
                .find(|status| Some(*status) == asked.status.as_deref())
                .unwrap_or(content::COMMENT_STATUSES[0].0);
            let with_status = Query(comments::Asked {
                status: Some(status.to_string()),
            });
            let written = comments::read(visit.engine(), member.clone(), with_status);
            let listed = read_answer::<CommentsAnswer>(written).await;
            let here = format!("{page_address}/commentaires");
            shown.comments =
                listed.map(|answer| content::comments(answer.comments, status, &here, &zone));
        }
        page.content = Some(shown);
    }
    if tab == "apparence" {
        let listed =
            read_answer::<AssetsAnswer>(images::read(visit.engine(), member.clone())).await;
        let assets = listed.map(|answer| answer.assets).unwrap_or_default();
        page.appearance = Some(appearance::appearance(
            &state, site, assets, &page.here, &zone,
        ));
    }
    if tab == "croissance" {
        let may_manage = state.rights.manage;
        let (votes_path, forum_path, catalog_path) = (
            format!("{api}/votes"),
            format!("{api}/forum"),
            format!("{api}/catalog"),
        );
        let (votes, forum, catalog) = tokio::join!(
            async {
                if may_manage {
                    visit.ask_bot_at::<VotesAnswer>(&votes_path).await
                } else {
                    None
                }
            },
            visit.ask_bot_at::<ForumAnswer>(&forum_path),
            async {
                // The roles are only picked in the form of a category.
                if may_manage && asked.forum.is_some() {
                    visit.ask_bot_at::<CatalogAnswer>(&catalog_path).await
                } else {
                    None
                }
            }
        );
        let answers = growth::Answers {
            votes,
            forum,
            roles: catalog.map(|answer| answer.roles).unwrap_or_default(),
        };
        let asked_of = growth::Asked {
            vote: asked.vote.as_deref(),
            category: asked.forum.as_deref(),
        };
        let site_url = format!("{}{}", state.base_url, site.slug);
        page.growth = Some(growth::growth(
            answers, &asked_of, may_manage, &page.here, &site_url, &zone,
        ));
    }
    if tab == "reglages" {
        let path = format!("{api}/catalog");
        let catalog = visit.ask_bot_at::<CatalogAnswer>(&path).await;
        page.settings = Some(settings::settings(&state, site, catalog));
    }
    if let Some(opened) = asked.gallery.as_deref() {
        let asked_of = gallery::Asked {
            gallery: opened,
            category: asked.category.as_deref().unwrap_or_default(),
            search: asked.gq.as_deref().unwrap_or_default(),
        };
        let path = format!("{api}/templates{}", asked_of.query());
        let listed = visit.ask_bot_at::<TemplatesAnswer>(&path).await;
        page.gallery = Some(gallery::gallery(
            listed,
            &asked_of,
            &page.here,
            state.rights.manage,
        ));
    }
    Ok(render_page(request, template, shell, "site", &page))
}

/// The tab of the address, an old one leading to the one that holds it now;
/// the overview when the member can't open it.
fn shown_tab(segment: &str, state: &SiteState) -> &'static str {
    let renamed = OLD_TABS
        .iter()
        .find(|(old, _)| *old == segment)
        .map_or(segment, |(_, now)| now);
    TABS.iter()
        .map(|(tab, ..)| *tab)
        .find(|tab| *tab == renamed && is_open(tab, state))
        .unwrap_or(TABS[0].0)
}

/// Whether the member has something to do in `tab`.
fn is_open(tab: &str, state: &SiteState) -> bool {
    let Rights {
        manage,
        wiki,
        blog,
        moderate_comments,
        ..
    } = state.rights;
    match tab {
        "contenu" => {
            manage
                || (wiki && state.modules.site_wiki)
                || ((blog || moderate_comments) && state.modules.site_blog)
        }
        "croissance" => manage || moderate_comments,
        "apparence" | "reglages" => manage,
        _ => true,
    }
}

fn wizard(state: &SiteState) -> Wizard {
    Wizard {
        slug: state.suggested_slug.clone().unwrap_or_default(),
        base_url: state.base_url.clone(),
        kinds: KINDS
            .iter()
            .map(|(key, label, description, icon, accent)| Kind {
                key,
                label: text(label),
                description: text(description),
                icon,
                accent,
            })
            .collect(),
    }
}
