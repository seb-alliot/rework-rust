//! What the views read.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use crate::{
    answers::{Annotation, Breakdown, Hourly, Legacy},
    drawing::chart_card::{Card, ChartCard, Metric, Needs},
    filters::Settings,
};
use dashboard_frame::visit::member_visit::Visit;
use guild_analytics::{
    activity::{activity_breakdown, activity_by_hour},
    kept::annotations,
    period_summary,
};
use tools::answers::route_answers::{query_in, read_answer};

/// Who reads, over what, and what the card may do.
pub struct Ask<'a> {
    pub visit: &'a Visit,
    pub settings: &'a Settings,
    pub zone: &'a Tz,
    pub api: String,
    /// The address of the page, under which it writes.
    pub here: String,
    pub may_delete_any: bool,
}

impl Ask<'_> {
    /// The card of `metrics` over `dates`, day by day: no hours, no unusual days.
    pub fn daily_card(
        &self,
        settings: &Settings,
        tab: &str,
        metrics: Vec<Metric>,
        dates: Vec<String>,
        annotations: &[Annotation],
        forecast_allowed: bool,
    ) -> Option<ChartCard> {
        Card {
            settings,
            tab,
            metrics,
            dates,
            hourly_possible: false,
            anomalies: &[],
            annotations,
            may_annotate: true,
            member_id: &self.visit.member.session.user_id,
            may_delete_any: self.may_delete_any,
            forecast_allowed,
            here: self.here.clone(),
        }
        .draw(None, None)
    }
}

/// What a chart card reads only when asked: the hours, the split by channel.
pub async fn read_on_demand(ask: &Ask<'_>, needs: Needs) -> (Option<Hourly>, Option<Breakdown>) {
    let query = ask.settings.query();
    let hourly = async {
        if needs.hourly {
            let path = format!(
                "/analytics/activity/hourly?{query}&tz={}",
                runique::urlencoding::encode(ask.zone.name())
            );
            read_answer::<Hourly>(async {
                activity_by_hour::read(
                    ask.visit.engine(),
                    ask.visit.member.clone(),
                    query_in(&path)?,
                )
                .await
            })
            .await
        } else {
            None
        }
    };
    let breakdown = async {
        match needs.breakdown {
            Some((metric, dimension)) => {
                let path = format!(
                    "/analytics/activity/breakdown?{query}&metric={metric}&dimension={dimension}"
                );
                read_answer::<Breakdown>(async {
                    activity_breakdown::read(
                        ask.visit.engine(),
                        ask.visit.member.clone(),
                        query_in(&path)?,
                    )
                    .await
                })
                .await
            }
            None => None,
        }
    };
    tokio::join!(hourly, breakdown)
}

/// The figures of the period alone: a day is read by half hours.
pub async fn read_legacy(ask: &Ask<'_>) -> Option<Legacy> {
    read_legacy_as(ask).await
}

/// The same answer, read as far as a view needs it.
pub async fn read_legacy_as<T: for<'de> Deserialize<'de>>(ask: &Ask<'_>) -> Option<T> {
    let path = legacy_path(ask);
    read_answer(async {
        period_summary::read(
            ask.visit.engine(),
            ask.visit.member.clone(),
            query_in(&path)?,
        )
        .await
    })
    .await
}

/// The same with who holds the server's tag, and the members of each role.
pub async fn read_whole_legacy(ask: &Ask<'_>) -> Option<Legacy> {
    let path = legacy_path(ask);
    read_answer(async {
        period_summary::whole::read(
            ask.visit.engine(),
            ask.visit.member.clone(),
            query_in(&path)?,
        )
        .await
    })
    .await
}

fn legacy_path(ask: &Ask<'_>) -> String {
    let mut path = format!(
        "/analytics?{}&tz={}",
        ask.settings.period_query(),
        runique::urlencoding::encode(ask.zone.name())
    );
    if !ask.settings.is_custom() && ask.settings.days() == 1 {
        path.push_str("&granularity=30");
    }
    path
}

pub async fn read_annotations(ask: &Ask<'_>) -> Vec<Annotation> {
    let path = format!("/analytics/annotations?{}", ask.settings.period_query());
    read_answer(async {
        annotations::read(
            ask.visit.engine(),
            ask.visit.member.clone(),
            query_in(&path)?,
        )
        .await
    })
    .await
    .unwrap_or_default()
}
