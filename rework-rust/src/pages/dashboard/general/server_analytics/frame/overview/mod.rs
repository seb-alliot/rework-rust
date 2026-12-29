//! The overview: the curve card (messages, voice, net joins), what is on
//! now, the facts of the period and three highlights leading to their view.
mod highlights;
mod requests;

use runique::prelude::*;

use super::answers::{Activity, Annotation, Content, TrendDay};
use crate::drawing::chart_card::{Card, ChartCard, written_number};
use guild_analytics::{activity::activity_by_day, conversation::posted_content};
use highlights::{Highlight, highlights, peak_of};
use tools::{
    answers::route_answers::{query_in, read_answer},
    writing::translated_texts::{decimal, number, percent, text, text_with},
};

pub use requests::{
    Ask, read_annotations, read_legacy, read_legacy_as, read_on_demand, read_whole_legacy,
};

/// The step of an hour needs a short period.
const HOURLY_MOST_DAYS: u32 = 14;

#[derive(Serialize)]
pub struct Overview {
    card: Option<ChartCard>,
    live: Option<Vec<FactShown>>,
    totals: Option<Vec<FactShown>>,
    /// The period facts take the whole width.
    totals_alone: bool,
    highlights: Vec<Highlight>,
}

#[derive(Serialize)]
pub struct FactShown {
    label: String,
    value: String,
    sub: Option<String>,
    tone: &'static str,
    href: Option<String>,
}

/// The curve card of the measures `ids` of `/analytics/activity`.
pub fn activity_card<'a>(
    ask: &'a Ask<'_>,
    activity: &'a Activity,
    annotations: &'a [Annotation],
    tab: &'a str,
    ids: &[&str],
) -> Card<'a> {
    let settings = ask.settings;
    Card {
        settings,
        tab,
        metrics: crate::drawing::chart_card::activity_metrics(activity, ids),
        dates: activity
            .series
            .iter()
            .map(|day| day.date_key.clone())
            .collect(),
        hourly_possible: settings.days() <= HOURLY_MOST_DAYS
            && settings.channel.is_none()
            && settings.role.is_none()
            && !settings.exclude_staff,
        anomalies: &activity.anomalies,
        annotations,
        may_annotate: true,
        member_id: &ask.visit.member.session.user_id,
        may_delete_any: ask.may_delete_any,
        forecast_allowed: !settings.is_custom(),
        here: ask.here.clone(),
    }
}

/// `None` when the statistics can't be read.
pub async fn load(ask: &Ask<'_>) -> Option<Overview> {
    let settings = ask.settings;
    let query = settings.query();
    let activity_path = format!("/analytics/activity?{query}");
    let content_path = format!("/analytics/content?{query}");
    let (activity, content, legacy, annotations) = tokio::join!(
        read_answer::<Activity>(async {
            activity_by_day::read(
                ask.visit.engine(),
                ask.visit.member.clone(),
                query_in(&activity_path)?,
            )
            .await
        }),
        read_answer::<Content>(async {
            posted_content::read(
                ask.visit.engine(),
                ask.visit.member.clone(),
                query_in(&content_path)?,
            )
            .await
        }),
        read_legacy(ask),
        read_annotations(ask),
    );
    let activity = activity?;
    let card = activity_card(
        ask,
        &activity,
        &annotations,
        "overview",
        &["messages", "voice", "net-joins"],
    );
    let (hourly, breakdown) = read_on_demand(ask, card.needs()).await;
    let card = card.draw(hourly, breakdown);
    let live = legacy
        .as_ref()
        .and_then(|legacy| legacy.live.as_ref())
        .map(|live| {
            let mut facts = vec![
                fact("anx_live_online", number(live.online_members)).tone("success"),
                fact("anx_live_idle", number(live.idle_members)),
                fact("anx_live_dnd", number(live.dnd_members)),
                fact("anx_live_voice", number(live.voice_connected)),
                fact("anx_live_humans", number(live.humans_count)),
                fact("anx_live_bots", number(live.bots_count)),
            ];
            if let Some(members) = activity.kpis.member_count {
                let label = if settings.include_bots {
                    "anx_kpi_members_with_bots"
                } else {
                    "anx_kpi_members"
                };
                facts.push(fact(label, number(members)));
            }
            facts
        });
    let totals = legacy.as_ref().and_then(|legacy| {
        let totals = legacy.totals.as_ref()?;
        let days = |count: i64| text_with("anx_fact_days", &[("count", &number(count))]);
        let peak = |read: fn(&TrendDay) -> f64| peak_of(&legacy.daily_trend, read);
        let (online, online_day) = peak(|day| day.peak_online);
        let (voice, voice_day) = peak(|day| day.peak_voice);
        let trend = totals.messages_trend;
        let mut sanctions = fact("anx_fact_sanctions", number(totals.sanctions));
        sanctions.href = Some(settings.href("moderation", &[]));
        Some(vec![
            fact("anx_fact_active_days", days(totals.active_days)),
            sanctions,
            fact("anx_fact_retention", percent(totals.retention_rate, 0)),
            fact(
                "anx_fact_tenure",
                days(totals.avg_tenure_days.round() as i64),
            ),
            fact("anx_fact_inactive", number(totals.inactive_members)),
            fact("anx_fact_peak_online", written_number(online)).sub(online_day),
            fact("anx_fact_peak_voice", written_number(voice)).sub(voice_day),
            fact(
                "anx_fact_trend",
                format!(
                    "{}{} %",
                    if trend >= 0.0 { "+" } else { "−" },
                    decimal(trend.abs(), 3)
                ),
            )
            .tone(if trend >= 0.0 { "success" } else { "error" }),
        ])
    });
    Some(Overview {
        card,
        totals_alone: live.is_none(),
        live,
        totals,
        highlights: highlights(&activity, content.as_ref(), settings),
    })
}

fn fact(label: &str, value: String) -> FactShown {
    FactShown {
        label: text(label),
        value,
        sub: None,
        tone: "",
        href: None,
    }
}

impl FactShown {
    fn tone(self, tone: &'static str) -> Self {
        Self { tone, ..self }
    }

    fn sub(self, sub: Option<String>) -> Self {
        Self { sub, ..self }
    }
}
