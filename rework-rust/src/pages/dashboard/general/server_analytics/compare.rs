//! Segments side by side: two or three roles, channels (or categories), or two
//! periods. A line a segment on the same chart, and a table of the key figures
//! with how far B is from A. The periods are laid day by day (D1, D2…), not on
//! the calendar. The segments come from the address, picked by a form.
use runique::prelude::*;

use super::{
    answers::Activity,
    chart_card::{SERIES, day_and_month, relative_delta, written_minutes, written_number},
    filters::{Choice, Field, Options, Settings},
    overview::Ask,
};
use crate::pages::dashboard::shared::{
    charts::{Chart, Layer, lines},
    measures::PageTab,
    translated_texts::{change_in, text, text_with},
};

const TAB: &str = "compare";
const LETTERS: [&str; 3] = ["A", "B", "C"];
/// The measures of the chart, as the bot names them, and their names.
const METRICS: [(&str, &str); 3] = [
    ("messages", "anx_metric_messages"),
    ("activeMembers", "anx_alert_m_active"),
    ("voiceMinutes", "anx_metric_voice"),
];

/// The segments the address asks for.
#[derive(Deserialize, Default)]
pub struct Asked {
    /// `channel`, `period`, or roles.
    segment: Option<String>,
    a: Option<String>,
    b: Option<String>,
    c: Option<String>,
    /// The bounds of period B, days.
    since: Option<String>,
    until: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Role,
    Channel,
    Period,
}

impl Kind {
    fn of(asked: Option<&str>) -> Self {
        match asked {
            Some("channel") => Self::Channel,
            Some("period") => Self::Period,
            _ => Self::Role,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Role => "role",
            Self::Channel => "channel",
            Self::Period => "period",
        }
    }
}

/// What `components/analytics/compare.html` shows.
#[derive(Serialize)]
pub struct Compare {
    kinds: Vec<PageTab>,
    metrics: Vec<PageTab>,
    form: Form,
    /// What is missing to compare.
    missing: Option<String>,
    voice_unavailable: bool,
    chart: Option<Chart>,
    heads: Vec<Head>,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Form {
    action: String,
    kept: Vec<Field>,
    is_period: bool,
    picks: Vec<Pick>,
    choices: Vec<Choice>,
    placeholder: String,
    since: String,
    until: String,
}

#[derive(Serialize)]
struct Pick {
    id: String,
    name: &'static str,
    label: String,
    color: &'static str,
    value: String,
}

#[derive(Serialize)]
struct Head {
    label: String,
    color: &'static str,
}

#[derive(Serialize)]
struct Row {
    label: String,
    values: Vec<String>,
    change: String,
}

/// A segment and what the bot answered for it.
struct Segment {
    label: String,
    activity: Option<Activity>,
}

/// A figure of the table: its label, how it is read in an answer, how it is written.
type Figure = (&'static str, fn(&Activity) -> f64, fn(f64) -> String);

pub async fn load(ask: &Ask<'_>, asked: &Asked, options: &Options) -> Compare {
    let settings = ask.settings;
    let kind = Kind::of(asked.segment.as_deref());
    let metric = METRICS
        .iter()
        .find(|(id, _)| settings.metric.as_deref() == Some(id))
        .unwrap_or(&METRICS[0])
        .0;
    let picked = [&asked.a, &asked.b, &asked.c].map(|pick| {
        pick.as_ref()
            .filter(|pick| !pick.trim().is_empty())
            .cloned()
    });
    let since = asked.since.clone().unwrap_or_default();
    let until = asked.until.clone().unwrap_or_default();
    let choices = match kind {
        Kind::Role => options.compare_roles(),
        _ => options.compare_places(),
    };
    let name_of = |id: &str| {
        choices
            .iter()
            .find(|choice| choice.id == id)
            .map_or_else(String::new, |choice| choice.name.clone())
    };
    // The address of this view with the segments kept, `changes` made to it.
    let kept = |changes: &[(&'static str, Option<String>)]| {
        let mut all: Vec<(&'static str, Option<String>)> = vec![
            (
                "segment",
                (kind != Kind::Role).then(|| kind.id().to_string()),
            ),
            ("a", picked[0].clone()),
            ("b", picked[1].clone()),
            ("c", picked[2].clone()),
            ("since", Some(since.clone()).filter(|day| !day.is_empty())),
            ("until", Some(until.clone()).filter(|day| !day.is_empty())),
        ];
        all.extend_from_slice(changes);
        settings.href(TAB, &all)
    };
    let kinds = [
        (Kind::Role, "anx_cmp_roles"),
        (Kind::Channel, "anx_cmp_channels"),
        (Kind::Period, "anx_cmp_periods"),
    ]
    .into_iter()
    .map(|(each, label)| PageTab {
        label: text(label),
        icon: "",
        // Another kind of segment empties the picks.
        href: settings.href(
            TAB,
            &[(
                "segment",
                (each != Kind::Role).then(|| each.id().to_string()),
            )],
        ),
        active: each == kind,
    })
    .collect();
    let metrics = METRICS
        .iter()
        .map(|(id, label)| PageTab {
            label: text(label),
            icon: "",
            href: kept(&[("metric", Some((*id).to_string()))]),
            active: *id == metric,
        })
        .collect();
    let form = Form {
        action: settings.address(TAB),
        kept: {
            let mut fields = settings.kept_fields(&["a", "b", "c", "since", "until"]);
            if kind != Kind::Role {
                fields.push(Field {
                    name: "segment",
                    value: kind.id().to_string(),
                });
            }
            fields
        },
        is_period: kind == Kind::Period,
        picks: (0..3)
            .map(|at| Pick {
                id: format!("cmp-pick-{at}"),
                name: ["a", "b", "c"][at],
                label: {
                    let mut label = text_with("anx_cmp_segment", &[("letter", LETTERS[at])]);
                    if at == 2 {
                        label.push_str(&format!(" ({})", text("anx_cmp_optional")));
                    }
                    label
                },
                color: SERIES[at],
                value: picked[at].clone().unwrap_or_default(),
            })
            .collect(),
        placeholder: text(if kind == Kind::Role {
            "anx_cmp_pick_role"
        } else {
            "anx_cmp_pick_channel"
        }),
        choices: choices.clone(),
        since: since.clone(),
        until: until.clone(),
    };
    let segments = read_segments(ask, settings, kind, &picked, &since, &until, &name_of).await;
    let Some(segments) = segments else {
        return Compare {
            kinds,
            metrics,
            form,
            missing: Some(text(if kind == Kind::Period {
                "anx_cmp_need_period"
            } else {
                "anx_cmp_need_two"
            })),
            voice_unavailable: false,
            chart: None,
            heads: Vec::new(),
            rows: Vec::new(),
        };
    };
    let written: fn(f64) -> String = if metric == "voiceMinutes" {
        written_minutes
    } else {
        written_number
    };
    let length = segments
        .iter()
        .map(|segment| {
            segment
                .activity
                .as_ref()
                .map_or(0, |activity| activity.series.len())
        })
        .max()
        .unwrap_or_default();
    let names = if kind == Kind::Period {
        (1..=length)
            .map(|day| text_with("anx_cmp_day_n", &[("n", &day.to_string())]))
            .collect()
    } else {
        segments
            .first()
            .and_then(|segment| segment.activity.as_ref())
            .map(|activity| {
                activity
                    .series
                    .iter()
                    .map(|day| day_and_month(&day.date_key))
                    .collect()
            })
            .unwrap_or_default()
    };
    let layers = segments
        .iter()
        .enumerate()
        .map(|(at, segment)| Layer {
            label: segment.label.clone(),
            color: SERIES[at],
            values: segment
                .activity
                .as_ref()
                .map(|activity| {
                    activity
                        .series
                        .iter()
                        .map(|day| match metric {
                            "voiceMinutes" => day.voice_minutes,
                            "activeMembers" => day.active_members,
                            _ => day.messages,
                        })
                        .collect()
                })
                .unwrap_or_default(),
        })
        .collect();
    let value =
        |segment: &Segment, read: fn(&Activity) -> f64| segment.activity.as_ref().map_or(0.0, read);
    let figures: [Figure; 4] = [
        (
            "anx_metric_messages",
            |activity| activity.kpis.messages.value,
            written_number,
        ),
        (
            "anx_alert_m_active",
            |activity| activity.kpis.active_members.value,
            written_number,
        ),
        (
            "anx_metric_per_active",
            |activity| {
                let active = activity.kpis.active_members.value;
                if active > 0.0 {
                    (activity.kpis.messages.value / active * 10.0).round() / 10.0
                } else {
                    0.0
                }
            },
            written_number,
        ),
        (
            "anx_metric_voice",
            |activity| activity.kpis.voice_minutes.value,
            written_minutes,
        ),
    ];
    let rows = figures
        .iter()
        .map(|(label, read, shown)| {
            let values: Vec<f64> = segments
                .iter()
                .map(|segment| value(segment, *read))
                .collect();
            let a = values.first().copied().unwrap_or_default();
            let b = values.get(1).copied().unwrap_or_default();
            Row {
                label: text(label),
                values: values.iter().map(|value| shown(*value)).collect(),
                change: match relative_delta(b, a) {
                    Some(delta) => change_in(delta, "percent", "n"),
                    None => text("anx_delta_new"),
                },
            }
        })
        .collect();
    Compare {
        kinds,
        metrics,
        form,
        missing: None,
        voice_unavailable: metric == "voiceMinutes"
            && segments.iter().any(|segment| {
                segment
                    .activity
                    .as_ref()
                    .is_some_and(|activity| !activity.voice_available)
            }),
        chart: Some(lines(names, layers, &written)),
        heads: segments
            .iter()
            .enumerate()
            .map(|(at, segment)| Head {
                label: segment.label.clone(),
                color: SERIES[at],
            })
            .collect(),
        rows,
    }
}

/// The segments to compare, read together; `None` while they are too few.
async fn read_segments(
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
