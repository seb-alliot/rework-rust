//! The latest changes of Kotbo.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{listed, text_with_count};
use crate::{
    cards::{About, Card, Empty, Line, first_lines},
    layout::Item,
};
use pages_core::dashboard::shared::writing::{
    local_dates::{LocalDate, Written},
    translated_texts::text,
};

/// Kotbo's last changes, from its public changelog.
#[derive(Deserialize)]
pub struct Changelog {
    #[serde(default)]
    commits: Vec<Commit>,
}

#[derive(Deserialize)]
struct Commit {
    #[serde(rename = "type")]
    kind: String,
    scope: Option<String>,
    title: String,
    description: Option<String>,
    date: Option<DateTime<Utc>>,
}

pub fn news(changelog: Option<&Changelog>, item: &Item, zone: &Tz) -> Card {
    let commits = changelog
        .map(|changelog| changelog.commits.as_slice())
        .unwrap_or_default();
    let lines = commits.iter().map(|commit| {
        let (name, tone) = match commit.kind.as_str() {
            "feat" => (text("home_type_feat"), "success"),
            "fix" => (text("home_type_fix"), "warning"),
            "refactor" => (text("home_type_refactor"), "primary"),
            "perf" => ("Perf".to_string(), "primary"),
            "test" => ("Test".to_string(), "neutral"),
            other => (other.to_string(), "neutral"),
        };
        let scope = commit.scope.as_deref().filter(|scope| !scope.is_empty());
        Line {
            about: Some(About {
                label: match scope {
                    Some(scope) => format!("{name} ({scope})"),
                    None => name,
                },
                tone: Some(tone),
                when: commit
                    .date
                    .as_ref()
                    .map(|date| long_ago(date, zone))
                    .unwrap_or_default(),
            }),
            title: commit.title.clone(),
            detail: commit.description.clone().filter(|said| !said.is_empty()),
            ..Line::default()
        }
    });
    let lines = first_lines(lines, if item.row_span >= 2 { 6 } else { 3 }, 3);
    Card {
        empty: if lines.is_empty() {
            Empty::new("home_no_updates", None, "")
        } else {
            None
        },
        parts: listed(lines),
        ..Card::default()
    }
}

/// `il y a 5min`, `Hier`, then the day after a month.
fn long_ago(date: &DateTime<Utc>, zone: &Tz) -> String {
    let minutes = (Utc::now() - date).num_minutes();
    match minutes {
        ..1 => text("home_rel_now"),
        1..60 => text_with_count("home_rel_min", minutes),
        60..1440 => text_with_count("home_rel_hours", minutes / 60),
        1440..2880 => text("home_rel_yesterday"),
        2880..43_200 => text_with_count("home_rel_days", minutes / 1440),
        _ => LocalDate::of(date, Written::ShortDay, zone).written(),
    }
}
