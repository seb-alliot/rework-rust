//! How the console writes its numbers, and what several of its pages draw of
//! them: a tile, a ranking in bars.
use chrono_tz::Tz;
use runique::{prelude::*, translation::current_lang};

use pages_core::dashboard::shared::{
    figures::{charts::spark, measures::Change},
    people::initial_avatars::DISCORD_IMAGES,
    writing::{
        local_dates::{LocalDate, Written},
        translated_texts::{decimal, number, text, text_with},
    },
};

/// The dates are written there until the browser writes them where it is.
pub const ZONE: Tz = Tz::Europe__Paris;
pub const NOTHING: &str = "–";
const LARGEST_WHOLE: f64 = 10_000.0;
const THOUSAND: f64 = 1e3;
const MILLION: f64 = 1e6;
const BILLION: f64 = 1e9;
const MINUTES_PER_HOUR: f64 = 60.0;
/// How many lines of a ranking show at first.
const USUAL_LINES: usize = 10;

/// `1 240` as it is, then `12,4 k`.
pub fn compact(value: f64) -> String {
    let size = value.abs();
    let (unit, name) = if size < LARGEST_WHOLE {
        return number(value.round() as i64);
    } else if size < MILLION {
        (THOUSAND, "cns_thousands")
    } else if size < BILLION {
        (MILLION, "cns_millions")
    } else {
        (BILLION, "cns_billions")
    };
    text_with(name, &[("n", &decimal(value / unit, 1))])
}

/// `45 min`, then `3 h`.
pub fn voice(minutes: f64) -> String {
    if minutes < MINUTES_PER_HOUR {
        let count = number(minutes.round() as i64);
        text_with("anx_unit_minutes", &[("count", &count)])
    } else {
        let count = compact(minutes / MINUTES_PER_HOUR);
        text_with("anx_unit_hours", &[("count", &count)])
    }
}

/// What `part` is of `whole`, with exactly `digits` decimals: `1,0 %`.
pub fn share(part: f64, whole: f64, digits: usize) -> String {
    if whole <= 0.0 {
        return NOTHING.to_string();
    }
    let written = format!("{:.digits$}", part / whole * 100.0);
    let written = if current_lang().code() == "fr" {
        written.replace('.', ",")
    } else {
        written
    };
    text_with("percent", &[("n", &written)])
}

/// `21 déc. 2026`, or a dash.
pub fn day(date: Option<&DateTime<Utc>>) -> LocalDate {
    match date {
        Some(date) => LocalDate::of(date, Written::Day, &ZONE),
        None => LocalDate::said(NOTHING.to_string()),
    }
}

/// `il y a 5 min`, up to months.
pub fn ago(date: Option<&DateTime<Utc>>) -> String {
    let Some(date) = date else {
        return text("cns_never");
    };
    let rounded = |value: f64| value.round() as i64;
    let minutes = rounded((Utc::now() - date).num_seconds() as f64 / 60.0);
    let hours = rounded(minutes as f64 / 60.0);
    let days = rounded(hours as f64 / 24.0);
    let (name, count) = if minutes < 1 {
        return text("cns_just_now");
    } else if minutes < 60 {
        ("cns_ago_minutes", minutes)
    } else if hours < 24 {
        ("cns_ago_hours", hours)
    } else if days < 60 {
        ("cns_ago_days", days)
    } else {
        ("cns_ago_months", rounded(days as f64 / 30.0))
    };
    text_with(name, &[("n", &number(count))])
}

/// `url` when the policy of the page lets it show.
pub fn discord_image(url: Option<&str>) -> Option<String> {
    url.filter(|url| url.starts_with(DISCORD_IMAGES))
        .map(str::to_string)
}

/// A figure of `components/admin/tiles.html`.
#[derive(Serialize)]
pub struct Tile {
    pub label: String,
    pub value: String,
    pub hint: String,
    pub icon: &'static str,
    pub tone: &'static str,
    /// Its recent curve.
    pub spark: Option<String>,
    /// Where it leads.
    pub href: &'static str,
}

/// What a ranking is about, before it is drawn.
pub struct Ranked {
    pub label: String,
    /// Said beside its name.
    pub sub: String,
    pub value: f64,
    pub href: Option<String>,
    pub image: Option<String>,
}

impl Ranked {
    pub fn new(label: String, value: f64) -> Self {
        Self {
            label,
            sub: String::new(),
            value,
            href: None,
            image: None,
        }
    }

    pub fn sub(self, sub: String) -> Self {
        Self { sub, ..self }
    }

    pub fn image(self, url: Option<&str>) -> Self {
        Self {
            image: discord_image(url),
            ..self
        }
    }

    pub fn leading_to(self, href: String) -> Self {
        Self {
            href: Some(href),
            ..self
        }
    }
}

/// `components/admin/bars.html`.
#[derive(Serialize)]
pub struct Bars {
    rows: Vec<Bar>,
    /// Said without any row.
    empty: String,
    /// None when they all show at first.
    more: Option<More>,
}

/// What the button that shows the others says, before and after.
#[derive(Serialize)]
struct More {
    all: String,
    fewer: String,
}

#[derive(Serialize)]
struct Bar {
    rank: usize,
    label: String,
    sub: String,
    value: String,
    width: f64,
    href: Option<String>,
    image: Option<String>,
    /// Shown once asked.
    is_beyond: bool,
}

impl Bars {
    pub fn of(items: Vec<Ranked>, empty: &str) -> Self {
        Self::written(items, empty, USUAL_LINES, |value| number(value as i64))
    }

    /// The same with `first` lines shown, their values written by `written`.
    pub fn written(
        items: Vec<Ranked>,
        empty: &str,
        first: usize,
        written: impl Fn(f64) -> String,
    ) -> Self {
        let highest = items.iter().map(|item| item.value).fold(1.0, f64::max);
        let more = (items.len() > first).then(|| More {
            all: text_with("cns_see_all_count", &[("n", &number(items.len() as i64))]),
            fewer: text("cns_see_fewer"),
        });
        Self {
            rows: items
                .into_iter()
                .enumerate()
                .map(|(at, item)| Bar {
                    rank: at + 1,
                    label: item.label,
                    sub: item.sub,
                    value: written(item.value),
                    width: item.value / highest * 100.0,
                    href: item.href,
                    image: item.image,
                    is_beyond: at >= first,
                })
                .collect(),
            empty: text(empty),
            more,
        }
    }
}

/// A line of a list of facts, `components/admin/facts.html`.
#[derive(Serialize)]
pub struct Fact {
    label: String,
    value: LocalDate,
    /// An id: written with a fixed width.
    is_code: bool,
}

impl Fact {
    pub fn said(label: &str, value: String) -> Self {
        Self::dated(label, LocalDate::said(value))
    }

    pub fn code(label: &str, value: String) -> Self {
        Self {
            is_code: true,
            ..Self::said(label, value)
        }
    }

    pub fn dated(label: &str, value: LocalDate) -> Self {
        Self::named(text(label), value)
    }

    /// The same for a name already in the language of the page.
    pub fn named(label: String, value: LocalDate) -> Self {
        Self {
            label,
            value,
            is_code: false,
        }
    }
}

/// A figure that opens nothing, of `components/admin/still_figures.html`.
#[derive(Serialize)]
pub struct StillFigure {
    label: String,
    value: String,
    /// Said under it, small.
    hint: Option<String>,
    /// The points of its small curve.
    spark: Option<String>,
    /// Against the period before.
    change: Option<Change>,
}

impl StillFigure {
    pub fn of(label: &str, value: String) -> Self {
        Self {
            label: text(label),
            value,
            hint: None,
            spark: None,
            change: None,
        }
    }

    pub fn count(label: &str, count: usize) -> Self {
        Self::of(label, number(count as i64))
    }

    pub fn hint(self, hint: Option<String>) -> Self {
        Self { hint, ..self }
    }

    pub fn changed(self, change: Option<Change>) -> Self {
        Self { change, ..self }
    }

    pub fn recent(self, values: &[f64]) -> Self {
        Self {
            spark: spark(values),
            ..self
        }
    }
}
