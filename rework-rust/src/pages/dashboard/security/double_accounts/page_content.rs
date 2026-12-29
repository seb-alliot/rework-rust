//! What the page shows of the tab opened.
use runique::{http::request::Request as Page, info, prelude::*};

use super::{Asked, MODULE, PARTS, PATH, TABS, TEMPLATE, Tab, texts::TEXTS};
use crate::{
    detections::{Detection, Detections, Report},
    groups::{ShownGroup, shown_groups},
    links::Links,
    network::Network,
    settings::Settings,
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    people::{role_rights::RoleRights, shown_members::MemberFiles},
    security::answers::blank,
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use forms_settings_cards::CardSettings;
use guild_core::access::Own;
use guild_members::double_accounts::evidence::suspects;
use guild_message_logs as message_logs;
use page_discord_logs::automod_triggers::{self, AutomodTriggers};
use page_regulation::{arrival::Lists, identity::Identity};
use tools::{
    answers::route_answers::{read_answer, read_long_answer},
    figures::measures::CountedTab,
    forms::htmx_forms::leaving_for,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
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
struct DoubleAccountsPage<'a> {
    guild_id: String,
    is_off: bool,
    module: PageModule,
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
    network: Option<Network<'a>>,
    identity: Option<Identity>,
    settings: Option<Settings>,
    rights: Option<RoleRights>,
    groups: Vec<ShownGroup>,
    automod: Option<AutomodTriggers>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct ScanDay {
    value: u32,
    label: String,
    picked: bool,
}

/// The page, or its parts for htmx.
pub(super) fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    tab: Tab,
    asked: Asked,
) -> impl Future<Output = Result<Response, Failure>> {
    Box::pin(async move {
        let (shell, suspects, telemetry) = tokio::join!(
            page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
            read_long_answer::<Suspects>(suspects::read(visit.engine(), Own(visit.member.clone()))),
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
            module: PageModule::of(&state, id, MODULE, PATH),
            tabs: tabs_of(&tab, id, count.as_deref()),
            tab: tab.0,
            page: link_to(id, PATH),
            here: here.clone(),
            query: asked.query(),
            may_moderate: visit.member.access.can_manage_settings() || state.may_moderate(MODULE),
            scan_days: scan_days(),
            telemetry: telemetry.map(|telemetry| telemetry.enabled),
            links: None,
            detections: None,
            report: None,
            network: None,
            identity: None,
            settings: None,
            rights: None,
            groups: Vec::new(),
            automod: None,
            text: kept_texts(TEXTS),
        };
        match tab.0 {
            "links" => {
                let zone = visit.timezone(engine).await?;
                page.links =
                    Links::ask(visit, &members, asked.status.as_deref(), &here, &zone).await;
                // The buttons keep the filter the page opened on.
                if let Some(links) = page.links.as_ref().filter(|links| links.status != "ALL") {
                    page.query = format!("status={}", links.status);
                }
            }
            "detections" => {
                let zone = visit.timezone(engine).await?;
                if let Some(suspects) = suspects {
                    if let Some(report) = asked.report.as_deref() {
                        page.report =
                            Report::ask(visit, &members, &suspects, report, &filtered, &zone).await;
                        // From the sheet of a member the bot no longer suspects.
                        if page.report.is_none() {
                            info!(request.notices => text("da_report_unavailable"));
                            return Ok(leaving_for(&request, &filtered));
                        }
                    }
                    page.detections = Some(Detections::of(suspects, &asked, &members, &here));
                }
            }
            "network" => page.network = suspects.as_deref().map(Network::of),
            "verification" => {
                let (channels, roles) = tokio::join!(
                    server_choices::text_channels(visit),
                    server_choices::roles(visit)
                );
                let lists = Lists {
                    channels: channels.unwrap_or_default(),
                    voice: Vec::new(),
                    roles: roles.unwrap_or_default(),
                };
                page.identity = Some(Identity::ask(visit, &lists, true).await);
            }
            "config" => {
                let (settings, rights, groups) = tokio::join!(
                    Settings::ask(visit),
                    RoleRights::ask(visit, MODULE),
                    shown_groups(engine, visit, &members),
                );
                page.settings = settings;
                page.rights = rights;
                page.groups = groups;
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
        let template = if shell.is_some() { TEMPLATE } else { PARTS };
        Ok(render_page(
            request,
            template,
            shell.as_ref(),
            "accounts",
            &page,
        ))
    })
}

/// The tabs, with how many are suspected.
fn tabs_of(open: &Tab, guild_id: &str, suspected: Option<&str>) -> Vec<CountedTab> {
    TABS.iter()
        .map(|&(each, label, icon)| CountedTab {
            label: text(label),
            icon,
            href: Tab(each).address(guild_id),
            active: each == open.0,
            count: suspected
                .filter(|_| each == "detections")
                .map(str::to_string),
        })
        .collect()
}

fn scan_days() -> Vec<ScanDay> {
    (1..=30)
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
        .collect()
}
