//! What the member did over the last thirty days, against the thirty before.
use chrono::Days as DaysOf;
use runique::prelude::*;

use super::Case;
use crate::guild::analytics::member_activity;
use crate::pages::dashboard::general::server_analytics::member_curve::{
    self, Asked, ChartCard, Days, Shown,
};
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};

const SHOWN: u64 = 30;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    /// Only the days they did something.
    daily_trend: Vec<Day>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Day {
    date_key: String,
    messages: f64,
    voice_minutes: f64,
}

/// `None` when nothing was recorded, or the bot doesn't answer.
pub async fn curve(case: &Case<'_>, asked: Asked, here: &str) -> Option<ChartCard> {
    let path = format!("/analytics/members?userId={}&period={}", case.id, SHOWN * 2);
    let answer = read_answer::<Answer>(async {
        member_activity::read_one(
            case.visit.engine(),
            case.visit.member.clone(),
            query_in(&path)?,
        )
        .await
    })
    .await?;
    let known: HashMap<&str, &Day> = answer
        .daily_trend
        .iter()
        .map(|day| (day.date_key.as_str(), day))
        .collect();
    let today = Utc::now().with_timezone(case.zone).date_naive();
    // The thirty days that end `after` days ago, the empty ones too.
    let days_until = |after: u64| -> Vec<Day> {
        (0..SHOWN)
            .rev()
            .map(|back| {
                let day = today.checked_sub_days(DaysOf::new(after + back));
                let key = day.unwrap_or(today).format("%Y-%m-%d").to_string();
                match known.get(key.as_str()) {
                    Some(day) => (*day).clone(),
                    None => Day {
                        date_key: key,
                        ..Default::default()
                    },
                }
            })
            .collect()
    };
    let (days, before) = (days_until(0), days_until(SHOWN));
    let messages = |days: &[Day]| days.iter().map(|day| day.messages).collect::<Vec<_>>();
    let voice = |days: &[Day]| days.iter().map(|day| day.voice_minutes).collect::<Vec<_>>();
    member_curve::curve(
        asked,
        Days {
            messages: messages(&days),
            voice: voice(&days),
            before: Some((messages(&before), voice(&before))),
            dates: days.into_iter().map(|day| day.date_key).collect(),
        },
        Shown {
            address: here,
            kept: Vec::new(),
            messages: "mcm_messages",
            voice: "mcm_voice",
        },
    )
}
