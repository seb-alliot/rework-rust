//! Après une mention: what the hour after an `@everyone`, an `@here` or the mention of a
//! role gives (messages, active members, departures), against the hour before. Under the
//! response times, read on its own: neither goes without the other.
use runique::prelude::*;

use guild_analytics::conversation::mass_mentions;
use server_analytics_frame::overview::Ask;
use tools::{
    answers::route_answers::{query_in, read_answer},
    writing::translated_texts::{date_and_time, decimal, number, percent, text},
};

/// What `/analytics/conversation/mentions` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    total: Followed,
    by_kind: Vec<Followed>,
    recent: Vec<Mention>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Followed {
    /// None for all of them.
    #[serde(default)]
    kind: String,
    pings: i64,
    compared: i64,
    messages_before: Option<f64>,
    messages_after: Option<f64>,
    active_before: Option<f64>,
    active_after: Option<f64>,
    leaves_before: i64,
    leaves_after: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mention {
    kind: String,
    sent_at: DateTime<Utc>,
    channel_name: Option<String>,
    messages_before: Option<f64>,
    messages_after: Option<f64>,
    active_before: Option<f64>,
    active_after: Option<f64>,
    leaves_before: Option<f64>,
    leaves_after: Option<f64>,
}

/// What `components/analytics/mass_mentions.html` shows.
#[derive(Serialize)]
pub struct MassMentions {
    /// By kind, then all of them; nothing when none was measured.
    rows: Vec<Row>,
    recent: Vec<Recent>,
}

#[derive(Serialize)]
struct Row {
    label: String,
    count: String,
    messages: Moved,
    active: Moved,
    leaves: String,
}

/// A mean before and after, and how much it moved.
#[derive(Serialize)]
struct Moved {
    values: String,
    change: String,
}

#[derive(Serialize)]
struct Recent {
    date: String,
    channel: String,
    kind: String,
    messages: String,
    active: String,
    leaves: String,
}

/// `None` when it couldn't be read.
pub async fn load(ask: &Ask<'_>) -> Option<MassMentions> {
    let path = format!("/analytics/conversation/mentions?{}", ask.settings.query());
    let answer = read_answer::<Answer>(async {
        mass_mentions::read(
            ask.visit.engine(),
            ask.visit.member.clone(),
            query_in(&path)?,
        )
        .await
    })
    .await?;
    if answer.total.pings == 0 {
        return Some(MassMentions {
            rows: Vec::new(),
            recent: Vec::new(),
        });
    }
    let by_kind = answer.by_kind.iter();
    let rows = by_kind.map(|followed| Row::of(followed, kind_label(&followed.kind)));
    Some(MassMentions {
        rows: rows
            .chain([Row::of(&answer.total, text("anx_mention_all"))])
            .collect(),
        recent: answer
            .recent
            .into_iter()
            .map(|mention| Recent {
                date: date_and_time(&mention.sent_at, ask.zone),
                channel: mention
                    .channel_name
                    .map_or_else(|| text("anx_channel_deleted"), |name| format!("#{name}")),
                kind: kind_label(&mention.kind),
                messages: before_after(mention.messages_before, mention.messages_after),
                active: before_after(mention.active_before, mention.active_after),
                leaves: before_after(mention.leaves_before, mention.leaves_after),
            })
            .collect(),
    })
}

fn kind_label(kind: &str) -> String {
    match kind {
        "everyone" | "here" => format!("@{kind}"),
        _ => text("anx_mention_role"),
    }
}

fn before_after(before: Option<f64>, after: Option<f64>) -> String {
    let [before, after] = [before, after]
        .map(|count| count.map_or_else(|| "–".to_string(), |count| decimal(count, 1)));
    format!("{before} → {after}")
}

impl Row {
    fn of(followed: &Followed, label: String) -> Self {
        let (before, after) = (followed.leaves_before, followed.leaves_after);
        Self {
            label,
            count: number(followed.pings),
            messages: Moved::of(followed.messages_before, followed.messages_after),
            active: Moved::of(followed.active_before, followed.active_after),
            leaves: if followed.compared > 0 {
                format!("{} → {}", number(before), number(after))
            } else {
                "–".to_string()
            },
        }
    }
}

impl Moved {
    fn of(before: Option<f64>, after: Option<f64>) -> Self {
        let known = before.filter(|before| *before != 0.0).zip(after);
        let change = known.map(|(before, after)| {
            let sign = if after >= before { "+" } else { "" };
            format!("{sign}{}", percent((after - before) / before * 100.0, 0))
        });
        Self {
            values: before_after(before, after),
            change: change.unwrap_or_default(),
        }
    }
}
