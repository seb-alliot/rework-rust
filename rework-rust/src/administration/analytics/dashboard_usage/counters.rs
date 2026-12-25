//! What is counted: the openings, the changes, the errors and the times.
use runique::prelude::*;

use super::counted_reads::Counted;
use crate::analytics::UtcDays;
use entities_settings::{
    dashboard_telemetry_daily_stat as stat, dashboard_telemetry_visitor as visitor,
};

/// The days read, on one server or on all.
#[derive(Clone, Copy)]
pub(super) struct Scope<'a> {
    pub(super) days: UtcDays,
    pub(super) guild_id: Option<&'a str>,
}

impl Scope<'_> {
    pub(super) fn stats(&self) -> Select<stat::Entity> {
        let (first, last) = self.days.keys();
        let rows = stat::Entity::find().filter(stat::Column::DateKey.between(first, last));
        match self.guild_id {
            Some(guild_id) => rows.filter(stat::Column::GuildId.eq(guild_id)),
            None => rows,
        }
    }

    pub(super) fn visitors(&self) -> Select<visitor::Entity> {
        let (first, last) = self.days.keys();
        let rows = visitor::Entity::find().filter(visitor::Column::DateKey.between(first, last));
        match self.guild_id {
            Some(guild_id) => rows.filter(visitor::Column::GuildId.eq(guild_id)),
            None => rows,
        }
    }
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Usage {
    pub(super) views: i64,
    pub(super) visitor_days: i64,
    pub(super) guilds: i64,
    active_ms: i64,
    time_samples: i64,
    pub(super) saves: i64,
    save_errors: i64,
    pub(super) api_errors: i64,
    blocked: i64,
    exits: i64,
}

impl Usage {
    pub(super) fn add(&mut self, event: &str, count: i64, value: i64) {
        match event {
            "page_view" => self.views += count,
            "page_time" => {
                self.active_ms += value;
                self.time_samples += count;
            }
            "save" => self.saves += count,
            "save_error" => self.save_errors += count,
            "api_error" => self.api_errors += count,
            "blocked" => self.blocked += count,
            "page_exit" => self.exits += count,
            _ => {}
        }
    }
}

#[derive(Default, Serialize)]
pub(super) struct Totals {
    #[serde(flatten)]
    pub(super) usage: Usage,
    pub(super) sessions: i64,
}

impl Totals {
    pub(super) fn add(&mut self, event: &str, count: i64, value: i64) {
        self.usage.add(event, count, value);
        if event == "session_start" {
            self.sessions += count;
        }
    }
}

#[derive(Serialize)]
pub(super) struct Page {
    #[serde(flatten)]
    pub(super) usage: Usage,
    pub(super) page: String,
    pub(super) feature: String,
}

#[derive(Serialize)]
pub(super) struct Feature {
    #[serde(flatten)]
    pub(super) usage: Usage,
    pub(super) feature: String,
    /// How many of its pages were opened.
    pub(super) pages: usize,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Day {
    pub(super) date_key: String,
    pub(super) views: i64,
    pub(super) visitor_days: i64,
    pub(super) sessions: i64,
    pub(super) saves: i64,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Health {
    pub(super) page: String,
    pub(super) latency_samples: i64,
    pub(super) latency_ms: i64,
    #[serde(skip)]
    pub(super) slow: i64,
    pub(super) slow_share: f64,
    pub(super) api_errors: i64,
    pub(super) js_errors: i64,
    pub(super) route_load_ms: i64,
    pub(super) route_loads: i64,
}

impl Health {
    pub(super) fn add(&mut self, row: &Counted) {
        match row.event.as_str() {
            "api_latency" => {
                self.latency_samples += row.count;
                self.latency_ms += row.value;
                if row.dimension == "gt3000" {
                    self.slow += row.count;
                }
            }
            "api_error" => self.api_errors += row.count,
            "js_error" => self.js_errors += row.count,
            "route_load" => {
                self.route_loads += row.count;
                self.route_load_ms += row.value;
            }
            _ => {}
        }
    }

    pub(super) fn errors(&self) -> i64 {
        self.api_errors + self.js_errors
    }

    pub(super) fn mean_latency(&self) -> f64 {
        self.latency_ms as f64 / self.latency_samples.max(1) as f64
    }
}
