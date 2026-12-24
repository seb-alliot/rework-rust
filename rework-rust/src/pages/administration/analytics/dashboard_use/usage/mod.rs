//! `/admin/analytics/usage`: what those who run a server open in the dashboard,
//! for how long, what they save, and where it fails them, as
//! `admin/analytics/DashboardUsageTab.svelte`. A visitor is counted once a day:
//! nobody is followed from one day to the next.
mod bot_answers;
mod measures;
mod page_content;
mod page_texts;

use runique::prelude::*;

use crate::{
    analytics::{Asked, Picked, or_note},
    layout::{searched_list::ListTools, visit::Visit},
    servers::server_sheet::overview::{BLUE, GREEN, ORANGE, YELLOW},
};
use bot_answers::Usage;
use kotbo_administration::analytics::dashboard_usage;
use page_content::{PageRow, Read, ServerFilter, UsageShown};
use page_texts::TEXTS;
use pages_core::dashboard::shared::answers::route_answers::read_long_answer_or_say;

const TEMPLATE: &str = "pages/administration/analytics/usage.html";

/// The curves, by what they are of, and the title of each.
pub(crate) const CURVES: [(&str, &str); 4] = [
    ("views", "cns_an_use_views"),
    ("visitorDays", "cns_an_use_visitors"),
    ("sessions", "cns_an_use_sessions"),
    ("saves", "cns_an_use_saves"),
];

const COLORS: [&str; 4] = [BLUE, ORANGE, GREEN, YELLOW];

const MOST_FEATURES: usize = 15;

const FEWEST_FEATURES: usize = 8;

const MOST_TABS: usize = 15;

const MOST_PAGES: usize = 10;

/// How many pages the table shows until all are asked for.
const FIRST_PAGES: usize = 15;

/// From there on, too many answers take over three seconds.
const SLOW_SHARE: f64 = 10.0;

pub(crate) async fn show(visit: Visit, picked: &Picked, asked: &Asked) -> Response {
    let mut asks = picked.asks();
    if !picked.guild.is_empty() {
        asks.insert("guildId".to_string(), picked.guild.clone());
    }
    let answer = dashboard_usage::read(visit.engine(), visit.admin(), Query(asks));
    let mut failure = None;
    let usage = or_note(read_long_answer_or_say::<Usage>(answer).await, &mut failure);
    let pages: Vec<PageRow> = usage
        .as_ref()
        .map(|usage| usage.pages.iter().map(PageRow::of).collect())
        .unwrap_or_default();
    let shown = UsageShown {
        server: ServerFilter::of(picked, asked),
        read: usage.map(|usage| Read::of(usage, picked)),
        tools: ListTools::of(
            "cns_an_use_search",
            ("cns_ftp_count_one", "cns_ftp_count_many"),
            &[("", "cns_filter_all", pages.len())],
        ),
        pages,
        first_pages: FIRST_PAGES,
    };
    picked.send(visit, TEMPLATE, TEXTS, failure, shown).await
}

/// `part` in percents of `whole`, 0 of nothing.
fn share_of(part: i64, whole: i64) -> f64 {
    if whole > 0 {
        part as f64 / whole as f64 * 100.0
    } else {
        0.0
    }
}
