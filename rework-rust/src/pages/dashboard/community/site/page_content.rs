//! What the page shows of the tab opened.
use chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use super::{
    Asked, MODULE, Making, OLD_TABS, PART, PATH, TABS, TEMPLATE,
    opened_tab::{
        Opened, appearance_tab, content_tab, gallery_of, growth_tab, overview_tab, settings_tab,
    },
    reasons,
    texts::TEXTS,
    wizard::{Wizard, wizard},
};
use crate::{
    saved::{Rights, Site, SiteState},
    tab_pages::{
        appearance::Appearance, content::Content, gallery::Gallery, growth::Growth,
        overview::Overview, settings::Settings,
    },
};
use base::common::web::response::Failure;
use guild_community_site::{SiteMember, state as site_state};
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        answers::route_answers::read_answer,
        figures::measures::PageTab,
        forms::htmx_forms::is_from_htmx,
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, text, text_with, texts},
    },
};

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

/// The tab of the page at `segment`, or its part for htmx; `making`: how a server
/// without a site gets one.
pub(super) async fn show(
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
        text: texts(TEXTS),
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
    page.tabs = page_tabs(tab, &state, &page_address);
    page.site_url = Some(format!("{}{}", state.base_url, site.slug));
    page.is_unplugged = !state.modules.site;
    page.suspended = site.suspended_at.as_ref().map(|_| {
        site.suspended_reason
            .clone()
            .unwrap_or_else(|| text("ste_suspended_desc"))
    });
    page.agent = Some(agent_of(&state, site, &zone));
    let opened = Opened {
        visit,
        member: &member,
        asked,
        state: &state,
        site,
        zone: &zone,
        api: &api,
        page_address: &page_address,
        here: &page.here.clone(),
    };
    match tab {
        "apercu" => page.overview = overview_tab(&opened).await,
        "contenu" => page.content = content_tab(&opened, segment).await,
        "apparence" => page.appearance = Some(appearance_tab(&opened).await),
        "croissance" => page.growth = Some(growth_tab(&opened).await),
        "reglages" => page.settings = Some(settings_tab(&opened).await),
        _ => {}
    }
    if let Some(asked) = asked.gallery.as_deref() {
        page.gallery = Some(gallery_of(&opened, asked).await);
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
pub(super) fn is_open(tab: &str, state: &SiteState) -> bool {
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

/// The tabs where the member has something to do.
fn page_tabs(tab: &str, state: &SiteState, page_address: &str) -> Vec<PageTab> {
    TABS.iter()
        .filter(|(each, ..)| is_open(each, state))
        .map(|(each, label, icon)| PageTab {
            label: text(label),
            icon,
            href: if *each == TABS[0].0 {
                page_address.to_string()
            } else {
                format!("{page_address}/{each}")
            },
            active: *each == tab,
        })
        .collect()
}

fn agent_of(state: &SiteState, site: &Site, zone: &Tz) -> Agent {
    Agent {
        site_id: site.id.clone(),
        zone: zone.name().to_string(),
        may_manage: state.rights.manage,
        active: text_with("ste_agent_active_title", &[("key", "{key}")]),
        since: text_with("ste_agent_active_since", &[("time", "{time}")]),
        interrupted: text_with(
            "ste_agent_interrupted",
            &[("name", "{name}"), ("time", "{time}")],
        ),
    }
}
