//! What the address asks for, and the addresses the page links to.
use std::fmt::Write as _;

use runique::prelude::*;

use super::{
    Content, PAGE_SIZE, RATINGS, ReviewsPage, TEXTS,
    bot_answers::{Found, Overall, Trend},
    figures::{Measure, Rated},
};
use base_writing::format::is_discord_id;
use dashboard_frame::people::shown_members::MemberFiles;
use tools::{
    figures::measures::PageTab,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{number, text, text_with},
    },
};

const PERIODS: [(&str, &str); 3] = [
    ("7", "th_period_7"),
    ("30", "th_period_30"),
    ("90", "th_period_90"),
];

pub(super) const SORTS: [(&str, &str); 4] = [
    ("newest", "tks2_sort_newest"),
    ("oldest", "tks2_sort_oldest"),
    ("rating_desc", "tks2_sort_best"),
    ("rating_asc", "tks2_sort_worst"),
];

#[derive(Clone, Deserialize, Default)]
#[serde(default)]
pub struct Asked {
    pub(super) days: String,
    /// `no` hides the period before.
    pub(super) compare: String,
    pub(super) metric: String,
    pub(super) q: String,
    pub(super) comments: String,
    pub(super) rating: String,
    pub(super) staff: String,
    pub(super) sort: String,
    pub(super) page: String,
}

/// What was received in a day, or in the whole period.
#[derive(Clone, Copy, Deserialize)]
pub(super) struct Period {
    pub(super) count: f64,
    /// `None` without any review.
    pub(super) average: Option<f64>,
    pub(super) comments: f64,
}

/// `asked` if it is one of the choices, else `usual`.
fn known_or_usual(asked: &str, choices: &[(&str, &str)], usual: &str) -> String {
    let is_known = choices.iter().any(|(value, _)| *value == asked);
    if is_known { asked } else { usual }.to_string()
}

impl Asked {
    pub(super) fn checked(self) -> Self {
        Self {
            days: known_or_usual(&self.days, &PERIODS, "30"),
            compare: known_or_usual(&self.compare, &[("no", "")], ""),
            metric: Measure::called(&self.metric).id.to_string(),
            q: self.q.trim().to_string(),
            comments: known_or_usual(&self.comments, &[("with", "")], ""),
            rating: known_or_usual(&self.rating, &RATINGS, ""),
            staff: Some(self.staff)
                .filter(|id| is_discord_id(id))
                .unwrap_or_default(),
            sort: known_or_usual(&self.sort, &SORTS, "newest"),
            page: self.page.parse().unwrap_or(1_u32).max(1).to_string(),
        }
    }

    pub(super) fn page(&self) -> u32 {
        self.page.parse().unwrap_or(1)
    }

    pub(super) fn is_filtered(&self) -> bool {
        [&self.q, &self.comments, &self.rating, &self.staff]
            .iter()
            .any(|filter| !filter.is_empty())
    }

    pub(super) fn reviews_path(&self) -> String {
        let mut path = format!(
            "/satisfaction/reviews?limit={PAGE_SIZE}&offset={}&days={}&sort={}&commentsOnly={}",
            (self.page() - 1).saturating_mul(PAGE_SIZE),
            self.days,
            self.sort,
            !self.comments.is_empty(),
        );
        for (key, value) in [
            ("q", &self.q),
            ("rating", &self.rating),
            ("staffId", &self.staff),
        ] {
            if !value.is_empty() {
                let _ = write!(path, "&{key}={}", runique::urlencoding::encode(value));
            }
        }
        path
    }
}

/// What is asked, and the addresses that change a part of it.
pub(super) struct Links<'a> {
    pub(super) asked: &'a Asked,
    pub(super) guild_id: &'a str,
    /// The page they are on.
    pub(super) path: &'a str,
    /// Who can't delete a review asks the administrators to.
    pub(super) deletes: bool,
    pub(super) files: Option<&'a MemberFiles<'a>>,
}

impl Links<'_> {
    /// The address with `change`, back to the first page of the reviews.
    pub(super) fn with(&self, change: impl FnOnce(&mut Asked)) -> String {
        let mut asked = self.asked.clone();
        asked.page = "1".to_string();
        change(&mut asked);
        let kept: Vec<String> = [
            ("days", &asked.days, "30"),
            ("compare", &asked.compare, ""),
            ("metric", &asked.metric, Measure::ALL[0].id),
            ("q", &asked.q, ""),
            ("comments", &asked.comments, ""),
            ("rating", &asked.rating, ""),
            ("staff", &asked.staff, ""),
            ("sort", &asked.sort, "newest"),
            ("page", &asked.page, "1"),
        ]
        .into_iter()
        .filter(|(_, value, usual)| value != usual)
        .map(|(key, value, _)| format!("{key}={}", runique::urlencoding::encode(value)))
        .collect();
        let page = link_to(self.guild_id, self.path);
        if kept.is_empty() {
            page
        } else {
            format!("{page}?{}", kept.join("&"))
        }
    }

    /// The same, at the list of the reviews.
    pub(super) fn to_reviews(&self, change: impl FnOnce(&mut Asked)) -> String {
        self.with(change) + "#reviews"
    }

    pub(super) fn page(
        &self,
        overall: Option<Overall>,
        trend: Option<&Trend>,
        found: Option<Found>,
    ) -> ReviewsPage {
        let is_compared = self.asked.compare.is_empty();
        ReviewsPage {
            deletes: self.deletes,
            periods: PERIODS
                .into_iter()
                .map(|(days, label)| PageTab {
                    label: text(label),
                    icon: "",
                    href: self.with(|asked| asked.days = days.to_string()),
                    active: self.asked.days == days,
                })
                .collect(),
            comparison: PageTab {
                label: text("th_compare_previous"),
                icon: if is_compared {
                    "check-square"
                } else {
                    "square"
                },
                href: self.with(|asked| {
                    asked.compare = if is_compared { "no" } else { "" }.to_string();
                }),
                active: is_compared,
            },
            is_empty: overall.as_ref().is_some_and(|overall| {
                overall.global.total_responses == 0 && overall.by_staff.is_empty()
            }),
            content: overall.map(|overall| Content {
                average: Rated::of(overall.global.average_rating),
                responses: text_with(
                    "e1_tickets_sat_responses",
                    &[("count", &number(overall.global.total_responses))],
                ),
                shares: self.shares(&overall.global.distribution),
                evolution: trend.map(|trend| self.evolution(trend, is_compared)),
                feed: self.feed(&overall.by_staff, found),
                staff: overall
                    .by_staff
                    .into_iter()
                    .map(|staff| self.staff_card(staff))
                    .collect(),
            }),
            here: link_to(self.guild_id, self.path),
            text: kept_texts(TEXTS),
        }
    }
}
