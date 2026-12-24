//! `/admin/analytics`: where the servers come from, what they pay, who stays and
//! what they open, as `admin/Analytics.svelte`. Each view has its address and its
//! file; what they share is here: the period, the comparison, the export.
mod acquisition;
mod alerts;
mod module_fleet;
mod names;
mod retention;
mod revenue;
mod segments;
mod server_drawer;
mod usage;
mod usage_details;
mod wording;

use chrono::{Months, TimeDelta};
use runique::prelude::*;

use super::{
    console::Console,
    server_sheet::{known, overview::DRAWINGS},
    visit::Visit,
};
use crate::{
    common::format::{is_discord_id, iso_date},
    pages::dashboard::shared::{
        measures::PageTab,
        page_links::query_of,
        translated_texts::{Texts, text, texts},
    },
};

/// The periods, and what each is called.
const PERIODS: [(&str, &str); 4] = [
    ("7d", "an_period_7d"),
    ("30d", "an_period_30d"),
    ("90d", "an_period_90d"),
    ("12m", "cns_an_period_year"),
];
const USUAL_PERIOD: &str = "30d";
const ON: &str = "1";

const VIEWS: [(&str, View); 7] = [
    ("funnel", View::Acquisition),
    ("revenue", View::Revenue),
    ("segments", View::Segments),
    ("retention", View::Retention),
    ("alerts", View::Alerts),
    ("usage", View::Usage),
    ("modules", View::Modules),
];

/// Said by the buttons over a view.
const HEAD_TEXTS: &[&str] = &[
    "an_export_csv",
    "anx_tab_compare",
    "cns_an_csv_exported",
    "cns_an_csv_failed",
    "cns_period",
    "cns_refresh",
    "cns_retry",
];

#[derive(Clone, Copy, PartialEq)]
enum View {
    Acquisition,
    Revenue,
    Segments,
    Retention,
    Alerts,
    Usage,
    Modules,
}

#[derive(Deserialize)]
pub struct ViewInPath {
    view: String,
}

/// What of it is shown.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    /// The view, in the links kept from before each had its address.
    tab: Option<String>,
    period: Option<String>,
    compare: Option<String>,
    curve: Option<String>,
    drawing: Option<String>,
    /// What the servers are grouped by, the group opened beside, and its page.
    by: Option<String>,
    open: Option<String>,
    page: Option<String>,
    /// The only server the usage is read of.
    guild: Option<String>,
    /// Shows the buttons nobody clicked.
    idle: Option<String>,
}

/// The same once checked. What a view has no use for is empty, and left out of
/// its links.
#[derive(Clone)]
struct Picked {
    view: View,
    period: &'static str,
    is_compared: bool,
    curve: &'static str,
    drawing: &'static str,
    by: &'static str,
    guild: String,
    shows_idle: bool,
    /// The dates of the period, as our routes read them.
    from: String,
    to: String,
}

/// The buttons over a view: `components/admin/analytics_actions.html`.
#[derive(Serialize)]
struct Head {
    /// None for what doesn't depend on the period.
    periods: Vec<PageTab>,
    compare: Option<Toggle>,
    export: Option<Export>,
    text: Texts,
}

#[derive(Serialize)]
struct Toggle {
    href: String,
    is_on: bool,
}

#[derive(Serialize)]
struct Export {
    href: String,
    /// The name of the file.
    file: String,
}

/// What a template of `pages/administration/analytics/` shows.
#[derive(Serialize)]
struct Page<T> {
    head: Head,
    /// Why some of it couldn't be read.
    failure: Option<String>,
    shown: T,
    text: Texts,
}

pub async fn analytics(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let former = asked.tab.as_deref().and_then(View::named);
    if let Some(view) = former.filter(|view| *view != View::Acquisition) {
        return Redirect::to(view.path()).into_response();
    }
    show(View::Acquisition, &asked, visit).await
}

/// An unknown view shows the first one.
pub async fn analytics_view(
    Path(ViewInPath { view }): Path<ViewInPath>,
    Query(asked): Query<Asked>,
    visit: Visit,
) -> Response {
    let view = View::named(&view).unwrap_or(View::Acquisition);
    show(view, &asked, visit).await
}

async fn show(view: View, asked: &Asked, visit: Visit) -> Response {
    let picked = Picked::of(view, asked);
    match view {
        View::Acquisition => acquisition::show(visit, &picked).await,
        View::Revenue => revenue::show(visit, &picked).await,
        View::Segments => segments::show(visit, &picked, asked).await,
        View::Retention => retention::show(visit, &picked).await,
        View::Alerts => alerts::show(visit, &picked).await,
        View::Usage => usage::show(visit, &picked, asked).await,
        View::Modules => module_fleet::show(visit, &picked).await,
    }
}

/// What was read; the first reason something wasn't is kept in `failure`.
fn or_note<T>(answer: Result<T, String>, failure: &mut Option<String>) -> Option<T> {
    match answer {
        Ok(answer) => Some(answer),
        Err(why) => {
            failure.get_or_insert(why);
            None
        }
    }
}

impl View {
    fn named(name: &str) -> Option<Self> {
        let view = VIEWS.iter().find(|(known, _)| *known == name);
        view.map(|(_, view)| *view)
    }

    /// As its address and the export call it.
    fn name(self) -> &'static str {
        VIEWS
            .iter()
            .find(|(_, view)| *view == self)
            .map_or("", |(name, _)| *name)
    }

    fn path(self) -> &'static str {
        match self {
            Self::Acquisition => "/admin/analytics",
            Self::Revenue => "/admin/analytics/revenue",
            Self::Segments => "/admin/analytics/segments",
            Self::Retention => "/admin/analytics/retention",
            Self::Alerts => "/admin/analytics/alerts",
            Self::Usage => "/admin/analytics/usage",
            Self::Modules => "/admin/analytics/modules",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Self::Acquisition => "cns_an_acquisition_about",
            Self::Revenue => "cns_an_revenue_about",
            Self::Segments => "cns_an_segments_about",
            Self::Retention => "cns_an_retention_about",
            Self::Alerts => "cns_an_alerts_about",
            Self::Usage => "cns_an_usage_about",
            Self::Modules => "cns_an_modules_about",
        }
    }

    /// The segments count every server, whatever the dates: no period there.
    fn has_period(self) -> bool {
        !matches!(self, Self::Segments | Self::Retention | Self::Alerts)
    }

    fn compares(self) -> bool {
        self.has_period()
    }

    /// The alerts aren't a table: their file said the view wasn't known.
    fn is_exported(self) -> bool {
        !matches!(self, Self::Alerts | Self::Usage | Self::Modules)
    }

    fn curves(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Revenue => &revenue::CURVES,
            Self::Usage => &usage::CURVES,
            _ => &[],
        }
    }
}

impl Picked {
    fn of(view: View, asked: &Asked) -> Self {
        let period = known(&PERIODS, asked.period.as_deref(), USUAL_PERIOD);
        let to = Utc::now().naive_utc();
        let from = match period {
            "7d" => to - TimeDelta::days(7),
            "90d" => to - TimeDelta::days(90),
            "12m" => to - Months::new(12),
            _ => to - TimeDelta::days(30),
        };
        let curves = view.curves();
        let usual_curve = curves.first().map_or("", |(name, _)| *name);
        let guild = asked.guild.as_deref().unwrap_or_default().trim();
        Self {
            view,
            period,
            is_compared: view.compares() && asked.compare.as_deref() == Some(ON),
            curve: known(curves, asked.curve.as_deref(), usual_curve),
            drawing: if curves.is_empty() && view != View::Modules {
                ""
            } else {
                known(&DRAWINGS, asked.drawing.as_deref(), DRAWINGS[0].0)
            },
            by: if view == View::Segments {
                let dimensions = &segments::DIMENSIONS;
                known(dimensions, asked.by.as_deref(), dimensions[0].0)
            } else {
                ""
            },
            guild: if view == View::Usage && is_discord_id(guild) {
                guild.to_string()
            } else {
                String::new()
            },
            shows_idle: view == View::Acquisition && asked.idle.as_deref() == Some(ON),
            from: iso_date(&from),
            to: iso_date(&to),
        }
    }

    fn link(&self) -> String {
        let when = |is_on: bool| if is_on { ON } else { "" };
        let query = query_of(&[
            ("period", self.period),
            ("compare", when(self.is_compared)),
            ("curve", self.curve),
            ("drawing", self.drawing),
            ("by", self.by),
            ("guild", &self.guild),
            ("idle", when(self.shows_idle)),
        ]);
        format!("{}{query}", self.view.path())
    }

    /// What our routes are asked: the period, and the one before when it is
    /// compared with.
    fn asks(&self) -> HashMap<String, String> {
        let mut asks = HashMap::from([
            ("from".to_string(), self.from.clone()),
            ("to".to_string(), self.to.clone()),
        ]);
        if self.is_compared {
            asks.insert("compare".to_string(), "previous".to_string());
        }
        asks
    }

    fn head(&self) -> Head {
        let view = self.view;
        Head {
            periods: PERIODS
                .iter()
                .filter(|_| view.has_period())
                .map(|(period, label)| PageTab {
                    label: text(label),
                    icon: "",
                    href: Self {
                        period,
                        ..self.clone()
                    }
                    .link(),
                    active: *period == self.period,
                })
                .collect(),
            compare: view.compares().then(|| Toggle {
                href: Self {
                    is_compared: !self.is_compared,
                    ..self.clone()
                }
                .link(),
                is_on: self.is_compared,
            }),
            export: view.is_exported().then(|| {
                let name = view.name();
                let query = query_of(&[
                    ("view", name),
                    ("from", &self.from),
                    ("to", &self.to),
                    ("dimension", self.by),
                ]);
                Export {
                    href: format!("/api/admin/analytics/export.csv{query}"),
                    file: format!("analytics-{name}-{}.csv", Utc::now().format("%Y-%m-%d")),
                }
            }),
            text: texts(HEAD_TEXTS),
        }
    }

    /// Sends the view as `template` shows it.
    async fn send<T: Serialize>(
        &self,
        visit: Visit,
        template: &str,
        names: &[&'static str],
        failure: Option<String>,
        shown: T,
    ) -> Response {
        let console =
            Console::of(&visit.session, self.view.path()).described(text(self.view.about()));
        let page = Page {
            head: self.head(),
            failure,
            shown,
            text: texts(names),
        };
        visit.show(template, &console, "analytics", &page).await
    }
}
