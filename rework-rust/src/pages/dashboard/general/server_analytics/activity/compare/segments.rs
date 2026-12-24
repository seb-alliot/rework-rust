//! The segments compared, as the address asks for them.
use runique::prelude::*;

use crate::{
    answers::Activity, drawing::chart_card::day_and_month, overview::Ask, tools::filters::Settings,
};
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

pub(super) const LETTERS: [&str; 3] = ["A", "B", "C"];

/// The segments the address asks for.
#[derive(Deserialize, Default)]
pub struct Asked {
    /// `channel`, `period`, or roles.
    pub(super) segment: Option<String>,
    pub(super) a: Option<String>,
    pub(super) b: Option<String>,
    pub(super) c: Option<String>,
    /// The bounds of period B, days.
    pub(super) since: Option<String>,
    pub(super) until: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Role,
    Channel,
    Period,
}

impl Kind {
    pub(super) fn of(asked: Option<&str>) -> Self {
        match asked {
            Some("channel") => Self::Channel,
            Some("period") => Self::Period,
            _ => Self::Role,
        }
    }

    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Role => "role",
            Self::Channel => "channel",
            Self::Period => "period",
        }
    }
}

/// A segment and what the bot answered for it.
pub(super) struct Segment {
    pub(super) label: String,
    pub(super) activity: Option<Activity>,
}

/// The segments to compare, read together; `None` while they are too few.
pub(super) async fn read_segments(
    ask: &Ask<'_>,
    settings: &Settings,
    kind: Kind,
    picked: &[Option<String>; 3],
    since: &str,
    until: &str,
    name_of: &(dyn Fn(&str) -> String + Sync),
) -> Option<Vec<Segment>> {
    let asked: Vec<(String, String)> = if kind == Kind::Period {
        if since.is_empty() || until.is_empty() {
            return None;
        }
        let query = settings.query();
        let filters = query
            .strip_prefix(&settings.period_query())
            .unwrap_or_default();
        vec![
            (text("anx_cmp_period_a"), query.clone()),
            (
                text_with(
                    "anx_cmp_period_b",
                    &[
                        ("start", &day_and_month(since)),
                        ("end", &day_and_month(until)),
                    ],
                ),
                format!(
                    "startDate={}&endDate={}{filters}",
                    urlencoding::encode(since),
                    urlencoding::encode(until)
                ),
            ),
        ]
    } else {
        let chosen: Vec<&String> = picked.iter().flatten().collect();
        if chosen.len() < 2 {
            return None;
        }
        chosen
            .into_iter()
            .map(|id| {
                let mut segment = settings.clone();
                if kind == Kind::Role {
                    segment.role = Some(id.clone());
                } else {
                    segment.channel = Some(id.clone());
                }
                (name_of(id.as_str()), segment.query())
            })
            .collect()
    };
    let paths: Vec<String> = asked
        .iter()
        .map(|(_, query)| format!("/analytics/activity?{query}"))
        .collect();
    // Three segments at most.
    let read = |at: usize| {
        let path = paths.get(at);
        async move {
            match path {
                Some(path) => ask.visit.ask_bot::<Activity>(path).await,
                None => None,
            }
        }
    };
    let (first, second, third) = tokio::join!(read(0), read(1), read(2));
    let answers = [first, second, third];
    Some(
        asked
            .into_iter()
            .zip(answers)
            .map(|((label, _), activity)| Segment { label, activity })
            .collect(),
    )
}
