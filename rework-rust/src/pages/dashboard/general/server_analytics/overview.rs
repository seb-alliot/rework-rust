//! The overview: the curve card (messages, voice, net joins), what is on
//! now, the facts of the period and three highlights leading to their view.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    answers::{Activity, Annotation, Breakdown, Content, Hourly, Legacy, TrendDay},
    chart_card::{Card, ChartCard, Needs, written_number},
    filters::Settings,
};
use crate::guild::analytics::activity_breakdown;
use crate::guild::analytics::activity_by_hour;
use crate::guild::analytics::annotations;
use crate::guild::analytics::period_summary;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::pages::dashboard::shared::{
    member_visit::Visit,
    translated_texts::{decimal, number, percent, short_day, text, text_with},
};

/// The step of an hour needs a short period.
const HOURLY_MOST_DAYS: u32 = 14;
/// The kinds of message, apart from text, and their names.
const TYPES: [(&str, &str); 7] = [
    ("typeImage", "anx_type_image"),
    ("typeGif", "anx_type_gif"),
    ("typeLink", "anx_type_link"),
    ("typeVideo", "anx_type_video"),
    ("typeSticker", "anx_type_sticker"),
    ("typeForward", "anx_type_forward"),
    ("typeVoice", "anx_type_voice"),
];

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

#[derive(Serialize)]
struct Highlight {
    label: String,
    title: String,
    image: Option<String>,
    description: Option<String>,
    cta: String,
    href: String,
}

/// Where the bot is asked and what the card may do.
pub struct Ask<'a> {
    pub visit: &'a Visit,
    pub settings: &'a Settings,
    pub zone: &'a Tz,
    pub api: String,
    /// The address of the page, under which it writes.
    pub here: String,
    pub may_delete_any: bool,
}

/// What a chart card reads only when asked: the hours, the split by channel.
pub async fn read_on_demand(ask: &Ask<'_>, needs: Needs) -> (Option<Hourly>, Option<Breakdown>) {
    let query = ask.settings.query();
    let hourly = async {
        if needs.hourly {
            let path = format!(
                "/analytics/activity/hourly?{query}&tz={}",
                urlencoding::encode(ask.zone.name())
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
                        ask.visit.request_to(&path),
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

/// The bot's own answer, for what it alone knows: who holds the server's tag,
/// and the members of each role.
pub async fn read_legacy_of_bot(ask: &Ask<'_>) -> Option<Legacy> {
    ask.visit.ask_bot(&legacy_path(ask)).await
}

fn legacy_path(ask: &Ask<'_>) -> String {
    let mut path = format!(
        "/analytics?{}&tz={}",
        ask.settings.period_query(),
        urlencoding::encode(ask.zone.name())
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
        metrics: super::chart_card::activity_metrics(activity, ids),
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

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>) -> Option<Overview> {
    let settings = ask.settings;
    let query = settings.query();
    let activity_path = format!("/analytics/activity?{query}");
    let content_path = format!("/analytics/content?{query}");
    let (activity, content, legacy, annotations) = tokio::join!(
        ask.visit.ask_bot::<Activity>(&activity_path),
        ask.visit.ask_bot::<Content>(&content_path),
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

/// The highest day of a daily measure, and that day.
fn peak_of(days: &[TrendDay], read: fn(&TrendDay) -> f64) -> (f64, Option<String>) {
    days.iter().fold((0.0, None), |(best, day), trend| {
        let value = read(trend);
        if value > best {
            (value, Some(short_day(&trend.date_key)))
        } else {
            (best, day)
        }
    })
}

fn share_of(part: f64, whole: f64) -> f64 {
    if whole > 0.0 {
        part / whole * 100.0
    } else {
        0.0
    }
}

fn highlights(
    activity: &Activity,
    content: Option<&Content>,
    settings: &Settings,
) -> Vec<Highlight> {
    let top_channel = activity.top_channels.first();
    let channel = Highlight {
        label: text("anx_highlight_channel"),
        title: top_channel.map_or_else(
            || "–".to_string(),
            |channel| format!("#{}", channel.name.as_deref().unwrap_or("?")),
        ),
        image: None,
        description: top_channel.map(|channel| {
            text_with(
                "anx_highlight_channel_desc",
                &[
                    ("count", &written_number(channel.messages)),
                    (
                        "share",
                        &percent(share_of(channel.messages, activity.kpis.messages.value), 1),
                    ),
                ],
            )
        }),
        cta: text("anx_highlight_channel_cta"),
        href: settings.href("channels", &[]),
    };
    let top_emoji = content.and_then(|content| content.emojis.first());
    let emoji = Highlight {
        label: text("anx_highlight_emoji"),
        title: match top_emoji {
            Some(emoji) if emoji.image_url.is_some() => {
                format!(":{}:", emoji.name.as_deref().unwrap_or("?"))
            }
            Some(emoji) => emoji.key.clone(),
            None => "–".to_string(),
        },
        image: top_emoji.and_then(|emoji| emoji.image_url.clone()),
        description: top_emoji.map(|emoji| {
            text_with(
                "anx_highlight_emoji_desc",
                &[("count", &written_number(emoji.count))],
            )
        }),
        cta: text("anx_highlight_content_cta"),
        href: settings.href("emojis", &[]),
    };
    let rising = content.and_then(rising_type);
    let shows_change = settings.compare && rising.as_ref().is_some_and(|rising| rising.2.is_some());
    let kind = Highlight {
        label: text(if shows_change {
            "anx_highlight_type_rising"
        } else {
            "anx_highlight_type_top"
        }),
        title: rising
            .as_ref()
            .map_or_else(|| "–".to_string(), |rising| rising.0.clone()),
        image: None,
        description: rising.map(|(_, share, delta)| {
            let mut said = text_with("anx_highlight_type_desc", &[("share", &percent(share, 1))]);
            if let Some(delta) = delta.filter(|_| settings.compare) {
                let sign = if delta >= 0.0 { "+" } else { "−" };
                let points = text_with(
                    "anx_unit_points",
                    &[("value", &decimal((delta.abs() * 10.0).round() / 10.0, 1))],
                );
                said.push_str(&format!(", {sign}{points}"));
            }
            said
        }),
        cta: text("anx_highlight_content_cta"),
        href: settings.href("content", &[]),
    };
    vec![channel, emoji, kind]
}

/// The kind of message, apart from text, whose share grew most: its name, its
/// share and how much it moved.
fn rising_type(content: &Content) -> Option<(String, f64, Option<f64>)> {
    let totals = &content.totals;
    let messages = totals.get("messages").copied().unwrap_or_default();
    if messages <= 0.0 {
        return None;
    }
    let previous = content
        .previous
        .as_ref()
        .filter(|previous| previous.get("messages").copied().unwrap_or_default() > 0.0);
    let mut best: Option<(String, f64, Option<f64>)> = None;
    for (key, label) in TYPES {
        let share = share_of(totals.get(key).copied().unwrap_or_default(), messages);
        let delta = previous.map(|previous| {
            let before = previous.get("messages").copied().unwrap_or_default();
            share - share_of(previous.get(key).copied().unwrap_or_default(), before)
        });
        let score = delta.unwrap_or(share);
        let beaten = best
            .as_ref()
            .is_none_or(|(_, share, delta)| score > delta.unwrap_or(*share));
        if beaten {
            best = Some((text(label), share, delta));
        }
    }
    best
}
