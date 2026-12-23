//! "Activity" on the home page: four measures, and the curve of the one picked
//! against the days before. The address holds the choice.
use runique::prelude::*;

use crate::guild::modules::plan::FREE;
use crate::pages::dashboard::shared::{
    charts::{Chart, Kind, Plot, Series},
    page_links::{home_of, link_to},
    translated_texts::{number, short_day, signed, text, text_with},
};

/// The days of the curve.
#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
pub enum Period {
    #[default]
    #[serde(rename = "7")]
    Week,
    #[serde(rename = "30")]
    Month,
}

impl Period {
    pub fn days(self) -> u8 {
        match self {
            Self::Week => 7,
            Self::Month => 30,
        }
    }

    /// The bot gives a week at most on the free plan.
    pub fn allowed_by(self, plan: &str) -> Self {
        if plan == FREE { Self::Week } else { self }
    }
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Measure {
    #[default]
    Messages,
    Active,
    NetJoins,
    Voice,
}

impl Measure {
    const ALL: [Self; 4] = [Self::Messages, Self::Active, Self::NetJoins, Self::Voice];

    /// Its name in the address.
    pub fn key(self) -> &'static str {
        match self {
            Self::Messages => "messages",
            Self::Active => "active",
            Self::NetJoins => "net-joins",
            Self::Voice => "voice",
        }
    }

    fn label(self) -> String {
        text(match self {
            Self::Messages => "anx_metric_messages",
            Self::Active => "anx_short_active",
            Self::NetJoins => "anx_short_net_joins",
            Self::Voice => "anx_short_voice",
        })
    }

    fn written(self, value: f64) -> String {
        let value = value.round() as i64;
        match self {
            Self::Voice => minutes(value),
            Self::NetJoins => signed(value),
            _ => number(value),
        }
    }

    fn total(self, totals: &Totals) -> Compared {
        match self {
            Self::Messages => totals.messages,
            Self::Active => totals.active_members,
            Self::NetJoins => totals.net_joins,
            Self::Voice => totals.voice_minutes,
        }
    }

    /// The day's value, and the one of the same day of the period before.
    fn on(self, day: &Day) -> (f64, f64) {
        match self {
            Self::Messages => (day.messages, day.prev_messages),
            Self::Active => (day.active_members, day.prev_active_members),
            Self::NetJoins => (day.joined - day.left, day.prev_joined - day.prev_left),
            Self::Voice => (day.voice_minutes, day.prev_voice_minutes),
        }
    }
}

/// `/analytics/activity`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    voice_available: bool,
    #[serde(rename = "kpis")]
    totals: Totals,
    series: Vec<Day>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Totals {
    messages: Compared,
    active_members: Compared,
    voice_minutes: Compared,
    net_joins: Compared,
}

#[derive(Clone, Copy, Deserialize)]
struct Compared {
    value: f64,
    previous: f64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Day {
    date_key: String,
    messages: f64,
    prev_messages: f64,
    voice_minutes: f64,
    prev_voice_minutes: f64,
    active_members: f64,
    prev_active_members: f64,
    joined: f64,
    left: f64,
    prev_joined: f64,
    prev_left: f64,
}

/// What `components/dashboard/activity_card.html` shows.
#[derive(Serialize)]
pub struct ActivityCard {
    periods: Vec<Choice>,
    measures: Vec<MeasureTab>,
    chart: Chart,
    details: String,
}

/// As the component `filters` takes them.
#[derive(Serialize)]
struct Choice {
    label: String,
    href: String,
    active: bool,
}

#[derive(Serialize)]
struct MeasureTab {
    label: String,
    value: String,
    href: String,
    active: bool,
    /// Against the period before, `None` when there was nothing.
    change: Option<String>,
    rises: bool,
}

impl ActivityCard {
    pub fn of(
        activity: &Activity,
        period: Period,
        picked: Measure,
        plan: &str,
        guild_id: &str,
    ) -> Self {
        let has_voice = activity.voice_available;
        let picked = if picked == Measure::Voice && !has_voice {
            Measure::default()
        } else {
            picked
        };
        let address = |period: Period, measure: Measure| {
            let (home, days, key) = (home_of(guild_id), period.days(), measure.key());
            format!("{home}?period={days}&metric={key}#activity")
        };
        let mut periods = vec![(Period::Week, "an_period_7d")];
        if plan != FREE {
            periods.push((Period::Month, "an_period_30d"));
        }
        Self {
            periods: periods
                .into_iter()
                .map(|(choice, label)| Choice {
                    label: text(label),
                    href: address(choice, picked),
                    active: choice == period,
                })
                .collect(),
            measures: Measure::ALL
                .into_iter()
                .filter(|measure| *measure != Measure::Voice || has_voice)
                .map(|measure| {
                    let total = measure.total(&activity.totals);
                    MeasureTab {
                        label: measure.label(),
                        value: measure.written(total.value),
                        href: address(period, measure),
                        active: measure == picked,
                        change: total.change(),
                        rises: total.value >= total.previous,
                    }
                })
                .collect(),
            chart: chart_of(&activity.series, picked),
            details: link_to(guild_id, "/analytics"),
        }
    }
}

impl Compared {
    /// `+12 %`; `None` when there is nothing to compare with.
    fn change(self) -> Option<String> {
        (self.previous > 0.0).then(|| {
            let percent = (self.value - self.previous) / self.previous * 100.0;
            text_with("percent", &[("n", &signed(percent.round() as i64))])
        })
    }
}

fn chart_of(series: &[Day], measure: Measure) -> Chart {
    let values = |read: fn((f64, f64)) -> f64| {
        series
            .iter()
            .map(|day| Some(read(measure.on(day))))
            .collect()
    };
    Plot {
        color: "var(--primary-color)",
        names: series.iter().map(|day| short_day(&day.date_key)).collect(),
        series: vec![
            Series {
                label: measure.label(),
                kind: Kind::Main,
                values: values(|(now, _)| now),
            },
            Series {
                label: text("anx_trend_previous"),
                kind: Kind::Previous,
                values: values(|(_, before)| before),
            },
        ],
        range: None,
        has_bars: false,
        written: &|value| measure.written(value),
    }
    .draw()
}

/// `45 min`, `2 h 05`.
fn minutes(total: i64) -> String {
    match (total / 60, total % 60) {
        (0, minutes) => text_with("age_minutes", &[("n", &minutes.to_string())]),
        (hours, minutes) => format!("{} h {minutes:02}", number(hours)),
    }
}
