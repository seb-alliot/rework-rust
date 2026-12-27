//! `/dashboard/{guild_id}/channel-health`: the channels that overflow and those
//! that fade. The channels are only analysed when the member asks (`?run=1`).
mod actions;
mod bot_answers;
mod channels;
mod page_texts;
mod presets;
mod routes;
mod settings_form;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use base_web::response::Failure;
use bot_answers::{Alert, Analysis, Answer};
use channels::{Alerts, Overview};
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    visit::member_visit::{Visit, render_page},
};
use forms_channels_management::{AppliedPreset, JudgedChannel, ResolvedAlert};
use guild_channels::health::{channel_analysis, channel_health};
use guild_core::access::Own;
use page_texts::TEXTS;
use presets::Presets;
use settings_form::{SETTINGS_FORM, SettingsForm};
use tools::{
    answers::route_answers::{read_answer, read_long_answer},
    figures::measures::PageTab,
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

pub use actions::{apply_preset, change_channel, resolve_alert, restore_channel};
pub use routes::routes;
pub use settings_form::save_settings;

const TEMPLATE: &str = "pages/dashboard/configuration/channel_health.html";

/// What its tabs and its buttons change, for htmx.
const PART: &str = "pages/dashboard/configuration/_channel_health_content.html";

const PATH: &str = "/channel-health";

const RESTORE_PATH: &str = "/channel-health/archives/restore";

const MODULE: &str = "channel_health";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Presets,
    Overview,
    Alerts,
    Config,
}

impl Tab {
    const ALL: [(Self, &str, &str, &str); 4] = [
        (
            Self::Presets,
            "",
            "channel_health_tab_presets",
            "sliders-horizontal",
        ),
        (
            Self::Overview,
            "overview",
            "channel_health_tab_overview",
            "pie-chart",
        ),
        (Self::Alerts, "alerts", "channel_health_tab_alerts", "bell"),
        (
            Self::Config,
            "config",
            "channel_health_tab_config",
            "settings",
        ),
    ];

    fn path(self) -> String {
        let (_, name, ..) = Self::ALL[self as usize];
        format!("{PATH}/{name}").trim_end_matches('/').to_string()
    }
}

#[derive(Default, Deserialize)]
pub struct AskedTab {
    tab: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    run: Option<String>,
}

/// What `pages/dashboard/configuration/channel_health.html` shows: the tab that
/// isn't `None`. The settings have their own `SettingsForm`.
#[derive(Serialize)]
struct HealthPage {
    is_off: bool,
    module: PageModule,
    tabs: Vec<PageTab>,
    /// The address that starts an analysis.
    analyse: String,
    is_answered: bool,
    presets: Option<Presets>,
    overview: Option<Overview>,
    alerts: Option<Alerts>,
    text: &'static Texts,
}

pub async fn channel_health(
    Extension(engine): Extension<AEngine>,
    tab: Result<Path<AskedTab>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = tab.ok().and_then(|Path(AskedTab { tab })| tab);
    let Some((tab, ..)) = Tab::ALL
        .into_iter()
        .find(|(_, name, ..)| tab.as_deref().unwrap_or_default() == *name)
    else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let Query(asked) = asked.unwrap_or_default();
    let runs = tab == Tab::Overview && asked.run.is_some();
    let settings = if tab == Tab::Config {
        Some(SettingsForm::of(&request, &visit).await?)
    } else {
        None
    };
    show(&engine, &visit, request, tab, runs, settings).await
}

/// The page, `settings` being those of its tab `Config`; its tab alone for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    tab: Tab,
    runs: bool,
    settings: Option<SettingsForm>,
) -> Result<Response, Failure> {
    let (shell, answer, zone, analysis) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<Answer>(channel_health::read(
            visit.engine(),
            Own(visit.member.clone())
        )),
        visit.timezone(engine),
        async {
            if runs {
                let member = Own(visit.member.clone());
                read_long_answer::<Analysis>(channel_analysis::read(visit.engine(), member)).await
            } else {
                None
            }
        },
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let mut page = HealthPage {
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, PATH),
        tabs: Tab::ALL
            .into_iter()
            .map(|(each, _, label, icon)| PageTab {
                label: text(label),
                icon,
                href: link_to(id, &each.path()),
                active: each == tab,
            })
            .collect(),
        analyse: link_to(id, &format!("{}?run=1", Tab::Overview.path())),
        is_answered: answer.is_some(),
        presets: None,
        overview: None,
        alerts: None,
        text: kept_texts(TEXTS),
    };
    if let Some(answer) = answer {
        let analysis = Analysed { runs, analysis };
        page.fill(&request, id, tab, answer, analysis, &zone);
        if let Some(settings) = settings.filter(|_| tab == Tab::Config) {
            request.context.insert(SETTINGS_FORM, &settings);
        }
    }
    if is_from_htmx(&request.headers) {
        return Ok(render_page(request, PART, None, MODULE, &page));
    }
    Ok(render_page(request, TEMPLATE, Some(&shell), MODULE, &page))
}

/// What the analysis gave, when it was asked for.
struct Analysed {
    runs: bool,
    analysis: Option<Analysis>,
}

impl HealthPage {
    /// What `tab` shows of the answer; the settings come with their own form.
    fn fill(
        &mut self,
        request: &Page,
        id: &str,
        tab: Tab,
        answer: Answer,
        Analysed { runs, analysis }: Analysed,
        zone: &chrono_tz::Tz,
    ) {
        let config = link_to(id, &Tab::Config.path());
        let action = link_to(id, &tab.path());
        match tab {
            Tab::Presets => {
                self.presets = Some(Presets::of(
                    request.form(AppliedPreset::NAME),
                    answer.config.as_ref(),
                    action,
                    &config,
                ));
            }
            Tab::Overview => {
                self.overview = Some(Overview {
                    form: request.form(JudgedChannel::NAME),
                    action,
                    is_on: answer.config.is_some_and(|config| config.enabled),
                    config,
                    has_failed: runs && analysis.is_none(),
                    counts: analysis.as_ref().map(Analysis::counts).unwrap_or_default(),
                    channels: analysis.map(|analysis| {
                        let channels = analysis.channels.into_iter();
                        channels.map(|channel| channel.shown(id)).collect()
                    }),
                });
            }
            Tab::Alerts => {
                let count = answer.pending_alerts.len().to_string();
                let shown = |alerts: Vec<Alert>| {
                    let alerts = alerts.into_iter();
                    alerts.map(|alert| alert.shown(id, zone)).collect()
                };
                self.alerts = Some(Alerts {
                    form: request.form(ResolvedAlert::NAME),
                    action,
                    title: text_with(
                        "channel_health_pending_alerts_heading",
                        &[("count", &count)],
                    ),
                    pending: shown(answer.pending_alerts),
                    history: shown(answer.history),
                    restore: link_to(id, RESTORE_PATH),
                    archives: answer
                        .archives
                        .into_iter()
                        .map(|archive| archive.shown(id, zone))
                        .collect(),
                    archive_form: request.form(JudgedChannel::NAME),
                });
            }
            Tab::Config => {}
        }
    }
}
