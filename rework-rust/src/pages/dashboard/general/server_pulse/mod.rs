//! `/dashboard/{guild_id}/pulse`: the server's health. Its score, each part of
//! it, and what the next days should look like, one tab each.
mod answer;
mod forecast;
mod overview;
mod reasons;
pub mod writes;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use self::{
    answer::{Predictions, Pulse},
    forecast::Forecast,
    overview::{Overview, Watch},
    reasons::{DIMENSIONS, Reason},
};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        htmx_forms::is_from_htmx,
        measures::{Figure, PageTab, Score},
        member_visit::{Visit, render_page},
        page_links::link_to,
        route_answers::{query_in, read_answer},
        translated_texts::{Texts, text, text_with, texts},
    },
};
use crate::{
    common::response::Failure,
    guild::{
        analytics::{predictions, pulse as scores},
        modules::plan::FREE,
    },
};

const TEMPLATE: &str = "pages/dashboard/general/server_pulse.html";
/// What its tabs, its curves and its forms change, for htmx.
const PART: &str = "pages/dashboard/general/_server_pulse_content.html";
const PATH: &str = "/pulse";
/// The page as the paid offers have it, filled with made-up figures.
const EXAMPLE: &str = "https://kotbo.fr/demo/pulse/predictions";

const TEXTS: &[&str] = &[
    "anx_delta_vs_previous",
    "anx_rcpt_channel",
    "anx_rcpt_channel_placeholder",
    "anx_rcpt_users",
    "anx_rcpt_users_hint",
    "anx_rcpt_users_placeholder",
    "anx_unlock_plus",
    "home_no_data",
    "mpx_demo",
    "pulse_act",
    "pulse_alerts_none",
    "pulse_alerts_title",
    "pulse_anomalies_desc",
    "pulse_anomalies_title",
    "pulse_benchmark_none",
    "pulse_confidence_hint",
    "pulse_confidence_low",
    "pulse_day_hint",
    "pulse_desc",
    "pulse_dim_no_factor",
    "pulse_empty_desc",
    "pulse_empty_title",
    "pulse_factors_unavailable",
    "pulse_forecast_desc",
    "pulse_forecast_label",
    "pulse_history_desc",
    "pulse_history_title",
    "pulse_hourly_title",
    "pulse_metrics_label",
    "pulse_partial_hint",
    "pulse_period_label",
    "pulse_pred_empty_desc",
    "pulse_pred_empty_title",
    "pulse_recompute",
    "pulse_seasonality_low",
    "pulse_title",
    "pulse_today_partial",
    "pulse_watch_create",
    "pulse_watch_desc",
    "pulse_watch_drop",
    "pulse_watch_manage",
    "pulse_watch_paused",
    "pulse_watch_title",
    "pulse_weekday_title",
    "pulse_why_desc",
    "pulse_why_down",
    "pulse_why_none",
    "pulse_why_title",
    "pulse_why_up",
];

#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Tab {
    /// Under the page's own address.
    #[default]
    Apercu,
    Sante,
    Predictions,
}

/// The end of the address, absent from the page's own.
#[derive(Deserialize)]
pub struct Place {
    #[serde(default)]
    tab: Tab,
}

#[derive(Deserialize, Default)]
pub struct Asked {
    /// The curve of the history, and the day detailed under it.
    metric: Option<String>,
    day: Option<String>,
    /// The days the forecast looks at, and its curve.
    days: Option<String>,
    series: Option<String>,
}

/// What `pages/dashboard/general/server_pulse.html` shows: one of its parts at a time.
#[derive(Serialize, Default)]
struct PulsePage {
    tabs: Vec<PageTab>,
    /// It couldn't be read.
    is_unavailable: bool,
    /// No day has a score yet.
    is_empty: bool,
    overview: Option<Overview>,
    watch: Option<Watch>,
    health: Option<Health>,
    forecast: Option<Forecast>,
    /// The forecast is closed to the free plan.
    locked: Option<Locked>,
    /// Where the forms are sent.
    here: String,
    text: Texts,
}

#[derive(Serialize)]
struct Health {
    figures: Vec<Figure>,
    parts: Vec<Part>,
    has_reasons: bool,
}

/// A part of the score.
#[derive(Serialize)]
struct Part {
    label: String,
    description: String,
    icon: &'static str,
    score: Score,
    weight: String,
    reasons: Vec<Reason>,
}

#[derive(Serialize)]
struct Locked {
    title: String,
    example: &'static str,
    offers: String,
}

pub async fn pulse(
    Extension(engine): Extension<AEngine>,
    place: Result<Path<Place>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Ok(Path(Place { tab })) = place else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, tab, &asked).await
}

async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: Tab,
    asked: &Asked,
) -> Result<Response, Failure> {
    let Some((shell, state)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let is_free = state.plan == FREE;
    let mut page = PulsePage {
        tabs: tabs(visit.guild_id(), tab, is_free),
        here: link_to(visit.guild_id(), PATH),
        text: texts(TEXTS),
        ..PulsePage::default()
    };
    match tab {
        Tab::Predictions if is_free => page.locked = Some(Locked::on(visit.guild_id())),
        Tab::Predictions => page.show_forecast(visit, asked).await,
        Tab::Apercu | Tab::Sante => page.show_scores(visit, tab, asked).await,
    }
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "pulse", &page))
}

fn tabs(guild_id: &str, current: Tab, is_free: bool) -> Vec<PageTab> {
    let locked = if is_free { "lock" } else { "trending-up" };
    [
        (
            Tab::Apercu,
            "pulse_tab_overview",
            "layout-dashboard",
            "/pulse",
        ),
        (Tab::Sante, "pulse_tab_health", "heart", "/pulse/sante"),
        (
            Tab::Predictions,
            "pulse_tab_predictions",
            locked,
            "/pulse/predictions",
        ),
    ]
    .into_iter()
    .map(|(tab, label, icon, path)| PageTab {
        label: text(label),
        icon,
        href: link_to(guild_id, path),
        active: tab == current,
    })
    .collect()
}

impl PulsePage {
    async fn show_forecast(&mut self, visit: &Visit, asked: &Asked) {
        let period = forecast::period_of(asked.days.as_deref());
        let predictions = read_answer::<Predictions>(async {
            let asked = query_in(&format!("/predictions?days={period}"))?;
            predictions::read(visit.engine(), visit.member.clone(), asked).await
        })
        .await;
        self.is_unavailable = predictions.is_none();
        self.forecast = Some(Forecast::of(
            predictions.as_ref(),
            visit.guild_id(),
            period,
            asked.series.as_deref(),
        ));
    }

    async fn show_scores(&mut self, visit: &Visit, tab: Tab, asked: &Asked) {
        let is_overview = tab == Tab::Apercu;
        let watch = async {
            if is_overview {
                Some(Watch::read(visit).await)
            } else {
                None
            }
        };
        let pulse = read_answer::<Pulse>(scores::read(visit.engine(), visit.member.clone()));
        let (pulse, watch) = tokio::join!(pulse, watch);
        let Some(pulse) = pulse else {
            self.is_unavailable = true;
            return;
        };
        if !pulse.has_data {
            self.is_empty = true;
            return;
        }
        if is_overview {
            let (metric, day) = (asked.metric.as_deref(), asked.day.as_deref());
            self.overview = Some(Overview::of(&pulse, visit.guild_id(), metric, day));
            self.watch = watch;
        } else {
            self.health = Some(Health::of(&pulse, visit.guild_id()));
        }
    }
}

impl Health {
    fn of(pulse: &Pulse, guild_id: &str) -> Self {
        let points = overview::points_of(pulse);
        let before = points.len().checked_sub(2).map(|at| &points[at].metrics);
        let factors = pulse.current.factors.as_deref().unwrap_or_default();
        Self {
            figures: overview::figures_of(&pulse.metrics, before, true),
            has_reasons: !factors.is_empty(),
            parts: DIMENSIONS
                .iter()
                .map(|dimension| Part {
                    label: text(dimension.label),
                    description: text(dimension.description),
                    icon: dimension.icon,
                    score: Score::of((dimension.of)(&pulse.current.scores).round() as i64),
                    weight: text_with(
                        "pulse_dim_weight",
                        &[("pct", &dimension.weight.to_string())],
                    ),
                    reasons: factors
                        .iter()
                        .filter(|factor| factor.dimension == dimension.id)
                        .map(|factor| Reason::of(factor, guild_id))
                        .collect(),
                })
                .collect(),
        }
    }
}

impl Locked {
    fn on(guild_id: &str) -> Self {
        Self {
            title: text_with("anx_tab_locked", &[("tab", &text("pulse_tab_predictions"))]),
            example: EXAMPLE,
            offers: link_to(guild_id, "/billing"),
        }
    }
}
