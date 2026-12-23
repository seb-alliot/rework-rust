//! `/dashboard/{guild_id}/security/accounts/{tab}`: the members with two
//! accounts, as `DoubleAccounts.svelte`. The links already made, the members
//! the bot suspects, the map of what binds them, the identity check, the
//! settings, and what Discord's own AutoMod stopped.
mod detections;
mod links;
mod network;
mod settings;
mod texts;

use runique::{axum::extract::rejection::PathRejection, prelude::*};

use self::{
    detections::{Detection, Detections, Filters, Report},
    links::Links,
    network::Network,
    settings::Settings,
};
use crate::common::response::Failure;
use crate::guild::message_logs;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    communication::regulation::{arrival::Lists, identity::Identity},
    layout::page_frame,
    moderation::discord_logs::automod_triggers::{self, AutomodTriggers},
    shared::{
        form_choices,
        measures::CountedTab,
        member_visit::Visit,
        page_links::link_to,
        role_rights::RoleRights,
        shown_members::MemberFiles,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/double_accounts.html";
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
    is_off: bool,
    modules: String,
    tabs: Vec<CountedTab>,
    tab: &'static str,
    /// The address of the tab, without its query.
    here: String,
    may_moderate: bool,
    scan_days: Vec<ScanDay>,
    /// What the scan says once done, the answer's counts read in it.
    scan_done: String,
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
    Query(asked): Query<Asked>,
    visit: Visit,
) -> Result<Response, Failure> {
    let asked_tab = in_path
        .ok()
        .and_then(|Path(InPath { tab })| tab)
        .unwrap_or_default();
    let tab = TABS
        .iter()
        .map(|(tab, ..)| *tab)
        .find(|tab| *tab == asked_tab)
        .unwrap_or("links");
    let (shell, suspects, telemetry) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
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
    let page_address = link_to(id, PATH);
    let here = if tab == "links" {
        page_address.clone()
    } else {
        format!("{page_address}/{tab}")
    };
    let members = MemberFiles::of(&visit, &state);
    let suspects = suspects.map(|suspects| suspects.detections);
    let count = suspects
        .as_ref()
        .filter(|found| !found.is_empty())
        .map(|found| found.len().to_string());
    let mut page = DoubleAccountsPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: TABS
            .iter()
            .map(|(each, label, icon)| CountedTab {
                label: text(label),
                icon,
                href: if *each == "links" {
                    page_address.clone()
                } else {
                    format!("{page_address}/{each}")
                },
                active: *each == tab,
                count: (*each == "detections").then(|| count.clone()).flatten(),
            })
            .collect(),
        tab,
        here: here.clone(),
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
        scan_done: text("da_scan_done")
            .replace("{scanned}", "{scannedCount}")
            .replace("{flagged}", "{flaggedCount}"),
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
    match tab {
        "links" => {
            let zone = visit.timezone(&engine).await?;
            page.links = Links::ask(&visit, &members, asked.status.as_deref(), &here, &zone).await;
        }
        "detections" => {
            let zone = visit.timezone(&engine).await?;
            if let Some(suspects) = suspects {
                if let Some(report) = asked.report.as_deref() {
                    page.report =
                        Report::ask(&visit, &members, &suspects, report, &here, &zone).await;
                }
                page.detections = Some(Detections::of(suspects, &asked.filters, &members, &here));
            }
        }
        "network" => page.network = suspects.map(|suspects| Network::of(&suspects)),
        "verification" => {
            let (channels, roles) = tokio::join!(
                form_choices::text_channels(&visit),
                form_choices::roles(&visit)
            );
            let lists = Lists {
                channels: channels.unwrap_or_default(),
                voice: Vec::new(),
                roles: roles.unwrap_or_default(),
            };
            page.identity = Some(Identity::ask(&visit, &lists, true).await);
        }
        "config" => {
            let (settings, rights) =
                tokio::join!(Settings::ask(&visit), RoleRights::ask(&visit, MODULE));
            page.settings = settings;
            page.rights = rights;
        }
        _ => {
            let zone = visit.timezone(&engine).await?;
            let days = automod_triggers::Asked {
                days: asked.days.unwrap_or_default(),
            };
            page.automod = AutomodTriggers::ask_at(&visit, &days, &zone, here).await;
        }
    }
    Ok(visit.show(TEMPLATE, &shell, "accounts", &page).await)
}
