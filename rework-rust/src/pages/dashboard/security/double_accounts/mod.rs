//! `/dashboard/{guild_id}/security/accounts/{tab}`: the members with two
//! accounts, as `DoubleAccounts.svelte`. The links already made, the members
//! the bot suspects, the map of what binds them, the identity check, the
//! settings, and what Discord's own AutoMod stopped. `writes.rs` says what is
//! written from it.
mod detections;
mod links;
mod network;
mod settings;
mod texts;
mod writes;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

pub use self::writes::{
    change_link, decide_detection, deploy_identity, keep_messages, save_identity, save_settings,
    scan_members,
};

use self::{
    detections::{Detection, Detections, Filters, Report},
    links::Links,
    network::Network,
    settings::Settings,
};
use super::answers::blank;
use crate::common::response::Failure;
use crate::formulaires::security::CardSettings;
use crate::guild::message_logs;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    communication::regulation::{arrival::Lists, identity::Identity},
    layout::page_frame,
    moderation::discord_logs::automod_triggers::{self, AutomodTriggers},
    shared::{
        form_choices,
        htmx_forms::{is_from_htmx, leaving_for},
        measures::CountedTab,
        member_visit::{Visit, render_page},
        page_links::link_to,
        role_rights::RoleRights,
        shown_members::MemberFiles,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/double_accounts.html";
/// What stands under its header.
const PARTS: &str = "pages/dashboard/security/_double_accounts.html";
const PATH: &str = "/security/accounts";
const MODULE: &str = "double_accounts";

/// The first is at the address of the page itself.
const TABS: [(&str, &str, &str); 6] = [
    ("links", "da_tab_links", "link-2"),
    ("detections", "da_tab_detections", "shield-alert"),
    ("network", "da_tab_network", "git-merge"),
    ("verification", "da_tab_verification", "shield-check"),
    ("config", "da_tab_config", "settings"),
    ("automod", "dam_tab", "shield-alert"),
];

/// One of [`TABS`], by its name.
#[derive(Clone, Copy, PartialEq)]
struct Tab(&'static str);

impl Tab {
    const LINKS: Self = Self("links");
    const CONFIG: Self = Self("config");
    /// Its script only reads the page as it opens.
    const VERIFICATION: Self = Self("verification");

    /// The first one for any other name.
    fn named(name: &str) -> Self {
        let found = TABS.iter().find(|(tab, ..)| *tab == name);
        found.map_or(Self::LINKS, |&(tab, ..)| Self(tab))
    }

    fn address(self, guild_id: &str) -> String {
        let page = link_to(guild_id, PATH);
        if self == Self::LINKS {
            page
        } else {
            format!("{page}/{}", self.0)
        }
    }
}

/// The days a scan reaches back, unless one is picked.
const SCAN_DAYS: u32 = 3;

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

/// `links`: `status`; `detections`: the filters and `report`, the member whose
/// report is open; `automod`: `days`.
#[derive(Deserialize, Default)]
pub struct Asked {
    status: Option<String>,
    #[serde(flatten)]
    filters: Filters,
    report: Option<String>,
    days: Option<String>,
}

impl Asked {
    /// What the tab is filtered by, the report left out, as an address holds it.
    fn query(&self) -> String {
        let status = [("status", &self.status), ("days", &self.days)];
        let pairs = status.into_iter().chain(self.filters.pairs());
        let pairs = pairs.filter_map(|(name, value)| Some((name, value.as_deref()?)));
        let pairs = pairs.filter(|(_, value)| !value.is_empty());
        let pairs = pairs.map(|(name, value)| format!("{name}={}", urlencoding::encode(value)));
        pairs.collect::<Vec<_>>().join("&")
    }

    /// `here`, the address of the tab, with its filters.
    fn address(&self, here: &str) -> String {
        match self.query() {
            query if query.is_empty() => here.to_string(),
            query => format!("{here}?{query}"),
        }
    }
}

/// `/detections`.
#[derive(Deserialize)]
struct Suspects {
    #[serde(default)]
    detections: Vec<Detection>,
}

/// `/message-logs/stats`: whether the messages are kept, which the smart
/// detection reads.
#[derive(Deserialize)]
struct Telemetry {
    #[serde(default)]
    enabled: bool,
}

/// What `pages/dashboard/security/double_accounts.html` shows.
#[derive(Serialize)]
struct DoubleAccountsPage {
    guild_id: String,
    is_off: bool,
    modules: String,
    tabs: Vec<CountedTab>,
    tab: &'static str,
    /// The page, where its buttons are sent.
    page: String,
    /// The address of the tab, without its query, and that query.
    here: String,
    query: String,
    may_moderate: bool,
    scan_days: Vec<ScanDay>,
    /// `None` while unknown: the smart detection reads the kept messages.
    telemetry: Option<bool>,
    links: Option<Links>,
    detections: Option<Detections>,
    report: Option<Report>,
    network: Option<Network>,
    identity: Option<Identity>,
    settings: Option<Settings>,
    rights: Option<RoleRights>,
    automod: Option<AutomodTriggers>,
    text: Texts,
}

#[derive(Serialize)]
struct ScanDay {
    value: u32,
    label: String,
    picked: bool,
}

pub async fn double_accounts(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = in_path.ok().and_then(|Path(InPath { tab })| tab);
    let tab = Tab::named(&tab.unwrap_or_default());
    if tab == Tab::VERIFICATION && is_from_htmx(&request.headers) {
        return Ok(leaving_for(&request, &tab.address(visit.guild_id())));
    }
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, tab, asked).await
}

/// The page, or its parts for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    tab: Tab,
    asked: Asked,
) -> Result<Response, Failure> {
    let (shell, suspects, telemetry) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.ask_bot::<Suspects>("/detections"),
        read_answer::<Telemetry>(message_logs::read_state(
            visit.engine(),
            visit.member.clone()
        )),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let here = tab.address(id);
    // The tab with its filters: where the report sends back, and what the buttons keep.
    let filtered = asked.address(&here);
    let members = MemberFiles::of(visit, &state);
    let suspects = suspects.map(|suspects| suspects.detections);
    let count = suspects
        .as_ref()
        .filter(|found| !found.is_empty())
        .map(|found| found.len().to_string());
    let mut page = DoubleAccountsPage {
        guild_id: id.to_string(),
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: TABS
            .iter()
            .map(|&(each, label, icon)| CountedTab {
                label: text(label),
                icon,
                href: Tab(each).address(id),
                active: each == tab.0,
                count: (each == "detections").then(|| count.clone()).flatten(),
            })
            .collect(),
        tab: tab.0,
        page: link_to(id, PATH),
        here: here.clone(),
        query: asked.query(),
        may_moderate: visit.member.access.can_manage_settings() || state.may_moderate(MODULE),
        scan_days: (1..=30)
            .map(|day| ScanDay {
                value: day,
                label: text_with(
                    if day > 1 {
                        "da_day_other"
                    } else {
                        "da_day_one"
                    },
                    &[("n", &day.to_string())],
                ),
                picked: day == SCAN_DAYS,
            })
            .collect(),
        telemetry: telemetry.map(|telemetry| telemetry.enabled),
        links: None,
        detections: None,
        report: None,
        network: None,
        identity: None,
        settings: None,
        rights: None,
        automod: None,
        text: texts(texts::TEXTS),
    };
    match tab.0 {
        "links" => {
            let zone = visit.timezone(engine).await?;
            page.links = Links::ask(visit, &members, asked.status.as_deref(), &here, &zone).await;
        }
        "detections" => {
            let zone = visit.timezone(engine).await?;
            if let Some(suspects) = suspects {
                if let Some(report) = asked.report.as_deref() {
                    page.report =
                        Report::ask(visit, &members, &suspects, report, &filtered, &zone).await;
                }
                page.detections = Some(Detections::of(suspects, &asked, &members, &here));
            }
        }
        "network" => page.network = suspects.map(|suspects| Network::of(&suspects)),
        "verification" => {
            let (channels, roles) = tokio::join!(
                form_choices::text_channels(visit),
                form_choices::roles(visit)
            );
            let lists = Lists {
                channels: channels.unwrap_or_default(),
                voice: Vec::new(),
                roles: roles.unwrap_or_default(),
            };
            page.identity = Some(Identity::ask(visit, &lists, true).await);
        }
        "config" => {
            let (settings, rights) =
                tokio::join!(Settings::ask(visit), RoleRights::ask(visit, MODULE));
            page.settings = settings;
            page.rights = rights;
        }
        _ => {
            let zone = visit.timezone(engine).await?;
            let days = automod_triggers::Asked {
                days: asked.days.unwrap_or_default(),
            };
            page.automod = AutomodTriggers::ask_at(visit, &days, &zone, here).await;
        }
    }
    let form = blank::<CardSettings>(&request, CardSettings::NAME);
    request.context.insert("cards_form", &form);
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PARTS, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "accounts", &page))
}
