//! What the page shows of the tab opened.
use runique::{http::request::Request as Page, prelude::*};

use super::{Asked, MODULE, PARTS, PATH, TABS, TEMPLATE, Tab, texts::TEXTS};
use crate::{
    detections::{Detection, Detections, Report},
    links::Links,
    network::Network,
    settings::Settings,
};
use base::common::web::response::Failure;
use formulaires::security::CardSettings;
use guild_message_logs as message_logs;
use page_discord_logs::automod_triggers::{self, AutomodTriggers};
use page_regulation::{arrival::Lists, identity::Identity};
use pages_core::dashboard::{
    layout::page_frame,
    security::answers::blank,
    shared::{
        answers::route_answers::read_answer,
        figures::measures::CountedTab,
        forms::{form_choices, htmx_forms::is_from_htmx},
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        people::{role_rights::RoleRights, shown_members::MemberFiles},
        writing::translated_texts::{Texts, text, text_with, texts},
    },
};

/// The days a scan reaches back, unless one is picked.
const SCAN_DAYS: u32 = 3;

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

/// The page, or its parts for htmx.
pub(super) async fn show(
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
        text: texts(TEXTS),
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
