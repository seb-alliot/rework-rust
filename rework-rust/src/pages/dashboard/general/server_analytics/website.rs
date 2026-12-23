//! The traffic of the server's site, as its own page shows it: without
//! cookies, over its own window of 7, 30 or 90 days.
use runique::prelude::*;

use super::overview::Ask;
use crate::{
    guild::community_site::{SiteMember, visits},
    pages::dashboard::{
        community::site::{
            saved::AnalyticsAnswer,
            traffic::{self, Traffic},
        },
        shared::{page_links::link_to, route_answers::read_answer},
    },
};

/// What `components/analytics/website.html` shows.
#[derive(Serialize)]
pub struct Website {
    /// The server has no site: where to make one.
    create: Option<String>,
    traffic: Option<Traffic>,
}

/// The traffic over `days`. `None` when it can't be read.
pub async fn load(ask: &Ask<'_>, days: &str) -> Option<Website> {
    let visit = ask.visit;
    let days = traffic::PERIODS
        .into_iter()
        .find(|known| *known == days)
        .unwrap_or(traffic::DEFAULT_PERIOD);
    let Extension(engine) = visit.engine();
    let member = SiteMember::of(&engine.db, &visit.member).await.ok()?;
    if member.site.is_none() {
        return Some(Website {
            create: Some(link_to(visit.guild_id(), "/site")),
            traffic: None,
        });
    }
    let over = Query(visits::Asked::over(days));
    let report = read_answer::<AnalyticsAnswer>(visits::read(visit.engine(), member, over)).await?;
    let metric = match ask.settings.metric.as_deref() {
        Some("visitors") => "visitors",
        _ => "views",
    };
    let here = ask.settings.address("website");
    Some(Website {
        create: None,
        traffic: Some(traffic::traffic(&report.report, &here, days, metric)),
    })
}
