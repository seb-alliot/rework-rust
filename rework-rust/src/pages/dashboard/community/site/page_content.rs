//! What the page shows of the tab opened.
use std::borrow::Cow;

use runique::chrono_tz::Tz;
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
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    visit::member_visit::{Visit, render_page},
};
use guild_community_site::{SiteMember, state as site_state};
use tools::{
    answers::route_answers::read_answer,
    figures::measures::PageTab,
    page::page_links::link_to,
    writing::translated_texts::{Texts, text, text_with, texts},
};

/// What `pages/dashboard/community/site.html` shows.
#[derive(Serialize)]
struct SitePage<'a> {
    is_off: bool,
    module: PageModule,
    /// `missing`: the site can't be read; `composing`: the page asks the bot
    /// for a site made from the server; `wizard`: the member makes it; `none`:
    /// no site, and the member can't make one; `shown`.
    state: &'static str,
    api: &'a str,
    /// Where the forms go.
    address: &'a str,
    here: &'a str,
    /// What to say when the bot refuses a write, by its code.
    reasons: String,
    tabs: Vec<PageTab>,
    tab: &'static str,
    site_url: Option<String>,
    /// The site's module is off: the site stays offline.
    is_unplugged: bool,
    /// Why Kotbo's team suspended the site.
    suspended: Option<Cow<'a, str>>,
    agent: Option<Agent<'a>>,
    wizard: Option<Wizard<'a>>,
    overview: Option<Overview<'a>>,
    content: Option<Content<'a>>,
    appearance: Option<Appearance<'a>>,
    growth: Option<Growth>,
    gallery: Option<Gallery<'a>>,
    settings: Option<Settings<'a>>,
    text: Texts,
}

/// What `site/agent_banner.js` needs to follow an MCP agent editing the site.
#[derive(Serialize)]
struct Agent<'a> {
    site_id: &'a str,
    /// The clock of the server, whose times it says.
    zone: &'static str,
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
    let (framed, member, zone) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        SiteMember::of(&engine.db, &visit.member),
        visit.timezone(engine),
    );
    let Some((shell, frame)) = framed? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let template = if shell.is_some() { TEMPLATE } else { PART };
    let id = visit.guild_id();
    let api = format!("/api/site-admin/{id}");
    let page_address = link_to(id, PATH);
    let member = member?;
    let state = read_answer::<SiteState>(site_state::read(visit.engine(), member.clone())).await;
    let mut page = SitePage {
        is_off: false,
        module: PageModule::of(&frame, id, MODULE, PATH),
        state: "missing",
        api: &api,
        address: &page_address,
        here: &page_address,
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
        return Ok(render_page(
            request,
            template,
            shell.as_ref(),
            "site",
            &page,
        ));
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
        return Ok(render_page(
            request,
            template,
            shell.as_ref(),
            "site",
            &page,
        ));
    };
    let tab = shown_tab(segment, &state);
    let zone = zone?;
    let here = address_of(tab, &page_address);
    page.state = "shown";
    page.tab = tab;
    page.here = &here;
    page.tabs = page_tabs(tab, &state, &page_address);
    page.site_url = Some(format!("{}{}", state.base_url, site.slug));
    page.is_unplugged = !state.modules.site;
    page.suspended = site.suspended_at.as_ref().map(|_| {
        let reason = site.suspended_reason.as_deref().map(Cow::Borrowed);
        reason.unwrap_or_else(|| text("ste_suspended_desc").into())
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
        here: &here,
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
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "site",
        &page,
    ))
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
            href: address_of(each, page_address),
            active: *each == tab,
        })
        .collect()
}

/// The first tab is at the address of the page.
fn address_of(tab: &str, page_address: &str) -> String {
    if tab == TABS[0].0 {
        page_address.to_string()
    } else {
        format!("{page_address}/{tab}")
    }
}

fn agent_of<'a>(state: &SiteState, site: &'a Site, zone: &Tz) -> Agent<'a> {
    Agent {
        site_id: &site.id,
        zone: zone.name(),
        may_manage: state.rights.manage,
        active: text_with("ste_agent_active_title", &[("key", "{key}")]),
        since: text_with("ste_agent_active_since", &[("time", "{time}")]),
        interrupted: text_with(
            "ste_agent_interrupted",
            &[("name", "{name}"), ("time", "{time}")],
        ),
    }
}
