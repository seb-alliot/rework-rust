//! The addresses that keep the settings, and what a saved view holds of them.
use std::fmt::Write as _;

use runique::prelude::*;

use super::{
    Field, USUAL_DAYS,
    asked::{Asked, ChartView, Period, filled},
    panels::PRESETS,
    settings::{Place, Settings},
};
use crate::drawing::time_series::Step;
use tools::page::page_links::home_of;

/// A saved view: the tab, the period and the filters of a moment, as the bot
/// keeps them.
#[derive(Deserialize, Serialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct SavedPayload {
    pub tab: String,
    pub(super) period: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    start: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    end: Option<String>,
    pub(super) compare: bool,
    pub(super) channel: Option<String>,
    pub(super) role: Option<String>,
    channel_type: Option<String>,
    pub(super) tag: Option<String>,
    pub(super) tenure: Option<String>,
    pub(super) exclude_staff: bool,
    pub(super) include_bots: bool,
}

fn with_params(address: &str, params: &[(&str, String)]) -> String {
    let query: Vec<String> = params
        .iter()
        .map(|(name, value)| format!("{name}={}", runique::urlencoding::encode(value)))
        .collect();
    if query.is_empty() {
        address.to_string()
    } else {
        format!("{address}?{}", query.join("&"))
    }
}

impl Settings {
    /// The settings of a curve shown by another page, over its own `days`.
    pub fn elsewhere(
        asked: Asked,
        address: &str,
        kept: Vec<(&'static str, String)>,
        days: u32,
    ) -> Self {
        Self {
            place: Some(Place {
                address: address.to_string(),
                kept,
            }),
            period: Period::Days(days),
            applied: None,
            ..Self::of(asked, "", None)
        }
    }

    /// The settings of a sheet that follows the period alone, at its own `address`.
    pub fn at(self, address: &str) -> Self {
        let kept = self.period_params();
        let days = self.days();
        Self {
            place: Some(Place {
                address: address.to_string(),
                kept,
            }),
            period: Period::Days(days),
            applied: None,
            ..self
        }
    }

    /// The period alone, as the bot reads it.
    pub fn period_query(&self) -> String {
        match &self.applied {
            Some((from, to)) => format!(
                "startDate={}&endDate={}",
                runique::urlencoding::encode(from),
                runique::urlencoding::encode(to)
            ),
            None => format!("period={}", self.days()),
        }
    }

    /// The period and every filter, as the bot reads them.
    pub fn query(&self) -> String {
        let mut query = self.period_query();
        for (name, value) in [
            ("channel", &self.channel),
            ("role", &self.role),
            ("channelType", &self.kind),
            ("tag", &self.tag),
            ("tenure", &self.tenure),
        ] {
            if let Some(value) = value {
                let _ = write!(query, "&{name}={}", runique::urlencoding::encode(value));
            }
        }
        if self.exclude_staff {
            query.push_str("&excludeStaff=1");
        }
        if self.include_bots {
            query.push_str("&includeBots=1");
        }
        query
    }

    /// The period as the address holds it, nothing for the usual one.
    fn period_params(&self) -> Vec<(&'static str, String)> {
        if let Some(place) = &self.place {
            return place.kept.clone();
        }
        let mut params = match self.period {
            Period::Days(USUAL_DAYS) => Vec::new(),
            Period::Days(days) => vec![("period", days.to_string())],
            Period::Custom => vec![("period", "custom".to_string())],
        };
        if let Some((from, to)) = &self.applied {
            params.push(("from", from.clone()));
            params.push(("to", to.clone()));
        }
        params
    }

    /// The link to `address` over the same period.
    pub fn over_period(&self, address: &str) -> String {
        with_params(address, &self.period_params())
    }

    /// What the address holds, its usual values left out.
    fn params(&self) -> Vec<(&'static str, String)> {
        let mut params = self.period_params();
        if !self.compare {
            params.push(("compare", "0".to_string()));
        }
        for (name, value) in [
            ("channel", &self.channel),
            ("role", &self.role),
            ("type", &self.kind),
            ("tag", &self.tag),
            ("tenure", &self.tenure),
            ("metric", &self.metric),
        ] {
            if let Some(value) = value {
                params.push((name, value.clone()));
            }
        }
        for (name, is_set) in [
            ("nostaff", self.exclude_staff),
            ("bots", self.include_bots),
            ("smooth", self.smooth),
            ("forecast", self.forecast),
        ] {
            if is_set {
                params.push((name, "1".to_string()));
            }
        }
        if self.step != Step::Auto {
            params.push(("step", self.step.id().to_string()));
        }
        if self.chart_view != ChartView::Line {
            params.push(("view", self.chart_view.id().to_string()));
        }
        params
    }

    /// What a view saved now, on `tab`, keeps.
    pub fn saved(&self, tab: &str) -> SavedPayload {
        let (start, end) = self.applied.clone().unzip();
        SavedPayload {
            tab: tab.to_string(),
            period: match self.period {
                Period::Days(days) => days.to_string(),
                Period::Custom => "custom".to_string(),
            },
            start,
            end,
            compare: self.compare,
            channel: self.channel.clone(),
            role: self.role.clone(),
            channel_type: self.kind.clone(),
            tag: self.tag.clone(),
            tenure: self.tenure.clone(),
            exclude_staff: self.exclude_staff,
            include_bots: self.include_bots,
        }
    }

    /// The link that puts a saved view back: its tab, its period when it is
    /// still one, and its filters in place of those of the page.
    pub fn href_of(&self, saved: &SavedPayload) -> String {
        let mut settings = self.clone();
        match (saved.period.as_str(), &saved.start, &saved.end) {
            ("custom", Some(start), Some(end)) => {
                settings.period = Period::Custom;
                settings.applied = Some((start.clone(), end.clone()));
            }
            (days, _, _) => {
                if let Some(days) = days.parse().ok().filter(|days| PRESETS.contains(days)) {
                    settings.period = Period::Days(days);
                    settings.applied = None;
                }
            }
        }
        settings.compare = saved.compare;
        settings.channel = filled(saved.channel.clone());
        settings.role = filled(saved.role.clone());
        settings.kind = filled(saved.channel_type.clone());
        settings.tag = filled(saved.tag.clone());
        settings.tenure = filled(saved.tenure.clone());
        settings.exclude_staff = saved.exclude_staff;
        settings.include_bots = saved.include_bots;
        // What belongs to one chart doesn't follow to another view.
        settings.metric = None;
        settings.all = None;
        settings.href(&saved.tab, &[])
    }

    /// The address of the view `tab`.
    pub fn address(&self, tab: &str) -> String {
        if let Some(place) = &self.place {
            return place.address.clone();
        }
        if tab == "overview" {
            format!("{}/analytics", home_of(&self.guild_id))
        } else {
            format!("{}/analytics/{tab}", home_of(&self.guild_id))
        }
    }

    /// The link to `tab`, with `changes` made to the address: `None` takes a
    /// value out.
    pub fn href(&self, tab: &str, changes: &[(&'static str, Option<String>)]) -> String {
        let mut params = self.params();
        for (name, value) in changes {
            params.retain(|(kept, _)| kept != name);
            if let Some(value) = value {
                params.push((name, value.clone()));
            }
        }
        with_params(&self.address(tab), &params)
    }

    /// The fields a form of the page sends along with its own.
    pub fn kept_fields(&self, own: &[&str]) -> Vec<Field> {
        self.params()
            .into_iter()
            .filter(|(name, _)| !own.contains(name))
            .map(|(name, value)| Field { name, value })
            .collect()
    }
}
