//! The views of the page, and what is asked of them.
use runique::{
    chrono::{Months, TimeDelta},
    prelude::*,
};

use super::{Asked, HEAD_TEXTS, ON, PERIODS, Page, USUAL_PERIOD};
use crate::{dashboard_use::usage, income::revenue, server_groups::segments};
use administration_frame::{choices::known, console::Console, curves::DRAWINGS, visit::Visit};
use base_writing::format::{is_discord_id, iso_date};
use tools::{
    figures::measures::PageTab,
    page::page_links::query_of,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const VIEWS: [(&str, View); 7] = [
    ("funnel", View::Acquisition),
    ("revenue", View::Revenue),
    ("segments", View::Segments),
    ("retention", View::Retention),
    ("alerts", View::Alerts),
    ("usage", View::Usage),
    ("modules", View::Modules),
];

#[derive(Clone, Copy, PartialEq)]
pub(super) enum View {
    Acquisition,
    Revenue,
    Segments,
    Retention,
    Alerts,
    Usage,
    Modules,
}

/// The same once checked. What a view has no use for is empty, and left out of
/// its links.
#[derive(Clone)]
pub(super) struct Picked {
    pub(super) view: View,
    pub(super) period: &'static str,
    pub(super) is_compared: bool,
    pub(super) curve: &'static str,
    pub(super) drawing: &'static str,
    pub(super) by: &'static str,
    pub(super) guild: String,
    pub(super) shows_idle: bool,
    /// The dates of the period, as our routes read them.
    pub(super) from: String,
    pub(super) to: String,
}

/// The buttons over a view: `components/admin/analytics_actions.html`.
#[derive(Serialize)]
pub(super) struct Head {
    /// None for what doesn't depend on the period.
    pub(super) periods: Vec<PageTab>,
    compare: Option<Toggle>,
    export: Option<Export>,
    text: &'static Texts,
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

impl View {
    pub(super) fn named(name: &str) -> Option<Self> {
        let view = VIEWS.iter().find(|(known, _)| *known == name);
        view.map(|(_, view)| *view)
    }

    /// As its address and the export call it.
    pub(super) fn name(self) -> &'static str {
        VIEWS
            .iter()
            .find(|(_, view)| *view == self)
            .map_or("", |(name, _)| *name)
    }

    pub(super) fn path(self) -> &'static str {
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
    pub(super) fn of(view: View, asked: &Asked) -> Self {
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

    pub(super) fn link(&self) -> String {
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
    pub(super) fn asks(&self) -> HashMap<String, String> {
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
            text: kept_texts(HEAD_TEXTS),
        }
    }

    /// Sends the view as `template` shows it.
    pub(super) async fn send<T: Serialize>(
        &self,
        visit: Visit,
        template: &str,
        names: &'static [&'static str],
        failure: Option<String>,
        shown: T,
    ) -> Response {
        let console =
            Console::of(&visit.session, self.view.path()).described(text(self.view.about()));
        let page = Page {
            head: self.head(),
            failure,
            shown,
            text: kept_texts(names),
        };
        visit.show(template, &console, "analytics", &page).await
    }
}
