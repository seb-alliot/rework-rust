//! The days far above or below the usual. A day is set against the four same
//! days of the week before it: a quiet weekend is no surprise.
use runique::prelude::*;

use super::reads::{Days, Reading, folded};
use crate::{
    activity::counters::Metric,
    median,
    reading::periods::{key, moved},
    remembered_channels::channel_names,
    share,
};
use base_discord::server_content::server::Server;
use base_writing::format::rounded;

/// How far back the usual of a day is looked for.
pub(super) const REFERENCE_DAYS: i64 = 28;
/// Fewer known days tell nothing.
const FEWEST_KNOWN: usize = 3;
/// How many are listed for each figure.
const SHOWN: usize = 6;

/// Which figure is out of the ordinary.
#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Figure {
    Messages,
    VoiceMinutes,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    Up,
    Down,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnusualDay {
    pub date_key: String,
    pub metric: Figure,
    pub value: i64,
    /// The middle of the days it is set against.
    pub expected: i64,
    pub direction: Direction,
    /// The channel that weighed the most on a day above the usual.
    pub driver: Option<Driver>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Driver {
    pub channel_id: String,
    pub name: Option<String>,
    pub share: f64,
}

/// The unusual days among those `over`, for the messages then for the voice.
pub(super) fn found_in(over: &[NaiveDate], days: &Days) -> Vec<UnusualDay> {
    let mut found = unusual(over, days, Figure::Messages);
    if days.has_voice {
        found.extend(unusual(over, days, Figure::VoiceMinutes));
    }
    found
}

fn unusual(over: &[NaiveDate], days: &Days, metric: Figure) -> Vec<UnusualDay> {
    // Below it, a rise of 200 % would only be three messages instead of one.
    let fewest = match metric {
        Figure::Messages => 20.0,
        Figure::VoiceMinutes => 60.0,
    };
    let counted = |day: NaiveDate| {
        days.days.get(&key(day)).map(|counted| match metric {
            Figure::Messages => counted.messages,
            Figure::VoiceMinutes => counted.voice_minutes,
        })
    };
    let mut found: Vec<(f64, UnusualDay)> = Vec::new();
    for day in over {
        let references: Vec<f64> = (1..=REFERENCE_DAYS / 7)
            .filter_map(|weeks| counted(moved(*day, -7 * weeks)))
            .map(|count| count as f64)
            .collect();
        if references.len() < FEWEST_KNOWN {
            continue;
        }
        let expected = median(references).unwrap_or(0.0);
        let count = counted(*day).unwrap_or(0);
        let value = count as f64;
        let is_high =
            value >= fewest && value >= expected * 1.8 && value - expected >= fewest / 2.0;
        let is_low = expected >= fewest * 1.5 && value <= expected * 0.35;
        let (direction, score) = if is_high {
            (Direction::Up, value / expected.max(1.0))
        } else if is_low {
            (Direction::Down, expected / value.max(1.0))
        } else {
            continue;
        };
        let unusual = UnusualDay {
            date_key: key(*day),
            metric,
            value: count,
            expected: rounded(expected) as i64,
            direction,
            driver: None,
        };
        found.push((score, unusual));
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.truncate(SHOWN);
    let mut found: Vec<UnusualDay> = found.into_iter().map(|(_, day)| day).collect();
    found.sort_by(|a, b| a.date_key.cmp(&b.date_key));
    found
}

/// The same with the channel that explains each day above the usual.
pub(super) async fn with_drivers(
    of: &Reading<'_>,
    server: Option<&Server>,
    mut found: Vec<UnusualDay>,
) -> Result<Vec<UnusualDay>, DbErr> {
    for (figure, metric) in [
        (Figure::Messages, Metric::Messages),
        (Figure::VoiceMinutes, Metric::Voice),
    ] {
        let explained = |day: &UnusualDay| day.metric == figure && day.direction == Direction::Up;
        let days: Vec<&str> = found
            .iter()
            .filter(|day| explained(day))
            .map(|day| day.date_key.as_str())
            .collect();
        if days.is_empty() {
            continue;
        }
        let Some(rows) = of.channels_on(metric, &days).await? else {
            continue;
        };
        for day in found.iter_mut().filter(|day| explained(day)) {
            let sums: Vec<(String, i64)> = rows
                .iter()
                .filter(|(date_key, ..)| *date_key == day.date_key)
                .map(|(_, channel_id, sum)| (channel_id.clone(), *sum))
                .collect();
            let total = sums.iter().map(|(_, sum)| sum).sum();
            day.driver = folded(server, &sums).first().and_then(|(id, sum)| {
                Some(Driver {
                    channel_id: String::from(*id),
                    name: None,
                    share: share(*sum, total)?,
                })
            });
        }
    }
    let ids = found.iter().filter_map(|day| day.driver.as_ref());
    let ids = ids.map(|driver| driver.channel_id.as_str());
    let names = channel_names(of.db, of.guild_id, server, ids).await?;
    for driver in found.iter_mut().filter_map(|day| day.driver.as_mut()) {
        driver.name = names.get(&driver.channel_id).cloned();
    }
    Ok(found)
}
