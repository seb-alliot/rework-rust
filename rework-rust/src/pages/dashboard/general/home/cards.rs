//! What most blocks of the home page are made of: a title with its link, figures,
//! some lines, a sentence. Shown by `components/home/card.html`.
use runique::prelude::Serialize;

use pages_core::dashboard::shared::{
    page::page_links::link_to,
    writing::{local_dates::DatedText, translated_texts::text},
};

#[derive(Default, Serialize)]
pub struct Card {
    pub icon: &'static str,
    /// Under the title.
    pub hint: Option<String>,
    /// Beside the title, all being well.
    pub state: Option<String>,
    pub link: Option<CardLink>,
    pub curve: Option<Curve>,
    pub figures: Vec<Stat>,
    /// A name and its value on a line each.
    pub facts: Vec<Stat>,
    pub notes: Vec<Said>,
    pub parts: Vec<Part>,
    pub empty: Option<Empty>,
}

#[derive(Serialize)]
pub struct CardLink {
    label: String,
    href: String,
}

impl CardLink {
    /// `path`: a page of the dashboard; `name`: the text of the link.
    pub fn to(guild_id: &str, path: &str, name: &str) -> Option<Self> {
        Some(Self {
            label: text(name),
            href: link_to(guild_id, path),
        })
    }
}

#[derive(Default, Serialize)]
pub struct Stat {
    pub label: String,
    pub value: String,
    /// Small, after the value.
    pub unit: &'static str,
    /// `success`, `warning`, `danger` or empty.
    pub tone: &'static str,
    pub icon: &'static str,
    /// How it moved, and the tone of it.
    pub change: Option<Said>,
    /// The bar under it, in percent.
    pub fill: Option<f64>,
}

impl Stat {
    pub fn new(label: &str, value: String) -> Self {
        Self {
            label: text(label),
            value,
            ..Self::default()
        }
    }

    pub fn toned(self, tone: &'static str) -> Self {
        Self { tone, ..self }
    }
}

/// `-` for what isn't known.
pub fn or_dash(value: Option<String>) -> String {
    value.unwrap_or_else(|| "-".to_string())
}

#[derive(Serialize)]
pub struct Said {
    text: String,
    tone: &'static str,
}

impl Said {
    pub fn new(text: String, tone: &'static str) -> Self {
        Self { text, tone }
    }
}

/// Some lines under a title of their own, or without any.
#[derive(Default, Serialize)]
pub struct Part {
    pub title: Option<String>,
    pub lines: Vec<Line>,
}

#[derive(Default, Serialize)]
pub struct Line {
    pub href: Option<String>,
    pub icon: &'static str,
    /// The tone of a dot before it.
    pub dot: &'static str,
    /// Of a step to go through.
    pub is_done: Option<bool>,
    /// Over its title: what it is about, and when it was.
    pub about: Option<About>,
    pub title: String,
    pub detail: Option<String>,
    pub date: Option<DatedText>,
    pub is_late: bool,
    pub aside: Option<String>,
    pub badge: Option<Said>,
    /// Marks the notification at this address as read.
    pub reads: Option<String>,
    /// Too many for a phone.
    pub is_more: bool,
}

#[derive(Serialize)]
pub struct About {
    pub label: String,
    /// `None` for plain words.
    pub tone: Option<&'static str>,
    pub when: String,
}

#[derive(Serialize)]
pub struct Empty {
    title: String,
    hint: Option<String>,
    icon: &'static str,
}

impl Empty {
    pub fn new(title: &str, hint: Option<&str>, icon: &'static str) -> Option<Self> {
        Some(Self {
            title: text(title),
            hint: hint.map(text),
            icon,
        })
    }
}

/// The last values, as an SVG `polyline` reads them in a square of 100.
#[derive(Serialize)]
pub struct Curve {
    points: String,
    color: &'static str,
}

impl Curve {
    pub fn of(history: &[f64], color: &'static str) -> Option<Self> {
        if history.len() < 2 {
            return None;
        }
        let highest = history.iter().copied().fold(f64::MIN, f64::max);
        let lowest = history.iter().copied().fold(f64::MAX, f64::min);
        let span = if highest > lowest {
            highest - lowest
        } else {
            1.0
        };
        let step = 100.0 / (history.len() - 1) as f64;
        let points = history
            .iter()
            .enumerate()
            .map(|(at, value)| {
                let y = 90.0 - (value - lowest) / span * 80.0;
                format!("{:.1},{y:.1}", at as f64 * step)
            })
            .collect::<Vec<_>>()
            .join(" ");
        Some(Self { points, color })
    }
}

/// `1.2k`, `3.4M`.
pub fn short_number(value: i64) -> String {
    match value {
        1_000_000.. => format!("{:.1}M", value as f64 / 1_000_000.0),
        1_000.. => format!("{:.1}k", value as f64 / 1_000.0),
        _ => value.to_string(),
    }
}

/// How many lines a block lists: more in a higher or a wider one.
pub fn line_count(usual: usize, cols: u8, rows: u8) -> usize {
    let higher = match rows {
        3.. => 6,
        2 => 3,
        _ => 0,
    };
    usual + higher + if cols >= 2 { 2 } else { 0 }
}

/// The first `count` lines; past `usual` they are left out on a phone, where every
/// block has one row.
pub fn first_lines(lines: impl IntoIterator<Item = Line>, count: usize, usual: usize) -> Vec<Line> {
    lines
        .into_iter()
        .take(count)
        .enumerate()
        .map(|(at, line)| Line {
            is_more: at >= usual,
            ..line
        })
        .collect()
}
