//! The traffic of the server's site, as its own page shows it: without
//! cookies, over its own window of 7, 30 or 90 days.
use runique::prelude::*;

use super::overview::Ask;
use crate::pages::dashboard::{
    community::site::{
        saved::{AnalyticsAnswer, SiteState},
        traffic::{self, Traffic},
    },
    shared::page_links::link_to,
};

/// What `components/analytics/website.html` shows.
#[derive(Serialize)]
pub struct Website {
    /// The server has no site: where to make one.
    create: Option<String>,
    traffic: Option<Traffic>,
}

/// The traffic over `days`. `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>, days: &str) -> Option<Website> {
    let visit = ask.visit;
    let api = format!("/api/site-admin/{}", visit.guild_id());
    let days = traffic::PERIODS
        .into_iter()
        .find(|known| *known == days)
        .unwrap_or(traffic::DEFAULT_PERIOD);
    let report_path = format!("{api}/analytics?days={days}");
    let (state, report) = tokio::join!(
        visit.ask_bot_at::<SiteState>(&api),
        visit.ask_bot_at::<AnalyticsAnswer>(&report_path),
    );
    if state?.site.is_none() {
        return Some(Website {
            create: Some(link_to(visit.guild_id(), "/site")),
            traffic: None,
        });
    }
    let metric = match ask.settings.metric.as_deref() {
        Some("visitors") => "visitors",
        _ => "views",
    };
    let here = ask.settings.address("website");
    Some(Website {
        create: None,
        traffic: Some(traffic::traffic(&report?.report, &here, days, metric)),
    })
}
