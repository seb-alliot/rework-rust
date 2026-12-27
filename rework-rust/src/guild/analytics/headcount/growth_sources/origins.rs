//! Where the newcomers come from, day by day.
use runique::prelude::*;

use super::Arrivals;
use crate::reading::periods::{Range, days_between};

#[derive(Serialize)]
pub struct ShownSource {
    pub key: String,
    pub kind: &'static str,
    pub label: Option<String>,
    pub total: i64,
    pub values: Vec<i64>,
}

/// Where a newcomer comes from.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Origin {
    Unknown,
    /// The server's own invitation.
    Vanity(String),
    /// Invitations given the same name.
    Label(String),
    Code(String),
}

impl Origin {
    fn of(
        code: Option<&str>,
        inviter: Option<&str>,
        vanity: Option<&str>,
        labels: &HashMap<String, String>,
    ) -> Self {
        let Some(code) = code.filter(|code| !code.is_empty()) else {
            return Self::Unknown;
        };
        if vanity == Some(code) {
            return Self::Vanity(code.to_string());
        }
        if let Some(label) = labels.get(code) {
            return Self::Label(label.clone());
        }
        match inviter.filter(|tag| !tag.is_empty()) {
            Some(tag) => Self::Code(format!("{code} ({tag})")),
            None => Self::Code(code.to_string()),
        }
    }
}

pub(super) struct Source {
    origin: Origin,
    pub(super) daily: Vec<i64>,
}

impl Source {
    fn total(&self) -> i64 {
        self.daily.iter().sum()
    }

    pub(super) fn shown(self) -> ShownSource {
        let total = self.total();
        let (key, kind, label) = match self.origin {
            Origin::Unknown => ("unknown".to_string(), "unknown", None),
            Origin::Vanity(code) => ("vanity".to_string(), "vanity", Some(code)),
            Origin::Label(label) => (format!("label:{label}"), "label", Some(label)),
            Origin::Code(code) => (format!("code:{code}"), "code", Some(code)),
        };
        ShownSource {
            key,
            kind,
            label,
            total,
            values: self.daily,
        }
    }
}

/// The arrivals by where they come from, the most frequent first.
pub(super) fn sources_of(
    arrivals: &[Arrivals],
    vanity: Option<&str>,
    labels: &HashMap<String, String>,
    range: &Range,
) -> Vec<Source> {
    let days = usize::try_from(range.days).unwrap_or(0);
    let mut sources: Vec<Source> = Vec::new();
    let mut place_of: HashMap<Origin, usize> = HashMap::new();
    for (code, inviter, day, came) in arrivals {
        let origin = Origin::of(code.as_deref(), inviter.as_deref(), vanity, labels);
        let place = *place_of.entry(origin.clone()).or_insert_with(|| {
            sources.push(Source {
                origin,
                daily: vec![0; days],
            });
            sources.len() - 1
        });
        let day = usize::try_from(days_between(range.start, *day) - 1).ok();
        if let Some(point) = day.and_then(|day| sources[place].daily.get_mut(day)) {
            *point += came;
        }
    }
    sources.sort_by(|a, b| {
        let by_total = b.total().cmp(&a.total());
        by_total.then_with(|| a.origin.cmp(&b.origin))
    });
    sources
}
