//! The advanced reading of the bot, one section at a time: `/analytics/advanced`.
//! Its own window of time: the period of the page doesn't touch it.
use runique::prelude::*;

use crate::{drawing::chart_card::written_number, overview::Ask};
use guild_analytics as analytics;
use pages_core::dashboard::shared::{
    answers::route_answers::{query_in, read_answer},
    writing::translated_texts::text,
};

/// What the bot answers for the activity.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ActivityAnswer {
    dau: f64,
    wau: f64,
    mau: f64,
    stickiness: f64,
    engagement: Engagement,
    comparison: Comparison,
    records: Records,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Engagement {
    messages_per_active: f64,
    voice_share: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Comparison {
    messages: Delta,
    voice_minutes: Delta,
    joins: Delta,
    leaves: Delta,
    reactions: Delta,
    avg_active_members: Delta,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Delta {
    current: f64,
    change_pct: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Records {
    messages: Option<Dated>,
    peak_voice: Option<Dated>,
    peak_online: Option<Dated>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Dated {
    date: String,
    value: f64,
}

/// What `components/analytics/advanced_activity.html` shows.
#[derive(Serialize)]
pub struct AdvancedActivity {
    stats: Vec<Stat>,
    comparison: Vec<Compared>,
    records: Vec<Record>,
    per_active: String,
    voice_share: String,
}

#[derive(Serialize)]
struct Stat {
    label: String,
    value: String,
}

#[derive(Serialize)]
struct Compared {
    label: String,
    value: String,
    change: String,
    /// `up`, `down` or `flat`.
    tone: &'static str,
}

#[derive(Serialize)]
struct Record {
    label: String,
    value: Option<String>,
    date: Option<String>,
}

pub async fn read<T: for<'de> Deserialize<'de>>(ask: &Ask<'_>, section: &str) -> Option<T> {
    let path = format!(
        "/analytics/advanced?section={section}&tz={}",
        urlencoding::encode(ask.zone.name())
    );
    read_answer(async {
        analytics::advanced::read(
            ask.visit.engine(),
            ask.visit.member.clone(),
            query_in(&path)?,
        )
        .await
    })
    .await
}

/// The figures of the activity: who comes back, this week against the one
/// before, the records. `None` when the bot didn't answer.
pub async fn activity(ask: &Ask<'_>) -> Option<AdvancedActivity> {
    let answer: ActivityAnswer = read(ask, "activity").await?;
    let stat = |label: &str, value: String| Stat {
        label: text(label),
        value,
    };
    let compared = |label: &str, delta: &Delta| {
        let percent = delta.change_pct;
        let (change, tone) = if percent > 0.0 {
            (format!("+{}%", written_number(percent)), "up")
        } else if percent < 0.0 {
            (format!("{}%", written_number(percent)), "down")
        } else {
            ("0%".to_string(), "flat")
        };
        Compared {
            label: text(label),
            value: written_number(delta.current),
            change,
            tone,
        }
    };
    let record = |label: &str, dated: &Option<Dated>| Record {
        label: text(label),
        value: dated.as_ref().map(|dated| written_number(dated.value)),
        date: dated.as_ref().map(|dated| dated.date.clone()),
    };
    let comparison = &answer.comparison;
    let records = &answer.records;
    Some(AdvancedActivity {
        stats: vec![
            stat("an_adv_dau", written_number(answer.dau)),
            stat("an_adv_wau", written_number(answer.wau)),
            stat("an_adv_mau", written_number(answer.mau)),
            stat(
                "an_adv_stickiness",
                format!("{}%", written_number(answer.stickiness)),
            ),
        ],
        comparison: vec![
            compared("an_adv_row_messages", &comparison.messages),
            compared("an_adv_row_voice_minutes", &comparison.voice_minutes),
            compared("an_adv_row_joins", &comparison.joins),
            compared("an_adv_row_leaves", &comparison.leaves),
            compared("an_adv_row_reactions", &comparison.reactions),
            compared("an_adv_row_avg_active", &comparison.avg_active_members),
        ],
        records: vec![
            record("an_adv_record_messages", &records.messages),
            record("an_adv_record_voice", &records.peak_voice),
            record("an_adv_record_online", &records.peak_online),
        ],
        per_active: written_number(answer.engagement.messages_per_active),
        voice_share: format!("{}%", written_number(answer.engagement.voice_share)),
    })
}
