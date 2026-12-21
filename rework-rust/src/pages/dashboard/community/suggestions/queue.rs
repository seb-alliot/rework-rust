//! Those left to decide, and how the module does.
use runique::prelude::*;

use super::{
    Asked, address,
    answer::{Answer, CategoryStats, Stats, Suggestion},
    cards::{Card, Reader, STALE_DAYS},
    history::NO_CATEGORY,
};
use crate::pages::dashboard::shared::translated_texts::{number, percent, text, text_with};

/// What the bot counts.
const STATS_DAYS: &str = "30";

#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Score,
    Oldest,
    Recent,
}

impl Sort {
    const ALL: [(Self, &'static str, &'static str); 3] = [
        (Self::Score, "score", "suggestions_sort_score"),
        (Self::Oldest, "oldest", "suggestions_sort_oldest"),
        (Self::Recent, "recent", "suggestions_sort_recent"),
    ];

    fn named(name: Option<&str>) -> Self {
        Self::ALL
            .into_iter()
            .find_map(|(sort, each, _)| (Some(each) == name).then_some(sort))
            .unwrap_or(Self::Score)
    }

    /// With the same score, the oldest has waited the longest.
    fn apply(self, queue: &mut [Suggestion]) {
        match self {
            Self::Score => queue.sort_by_key(|one| (-one.score(), one.created_at)),
            Self::Oldest => queue.sort_by_key(|one| one.created_at),
            Self::Recent => queue.sort_by_key(|one| std::cmp::Reverse(one.created_at)),
        }
    }
}

#[derive(Serialize)]
pub struct Queue {
    figures: Vec<Figure>,
    has_channel: bool,
    settings: String,
    /// What to say of those that wait; `None` when none is forgotten.
    stale: Option<Stale>,
    /// Nothing was suggested for a while.
    quiet: Option<String>,
    sorts: Vec<Filter>,
    cards: Vec<Card>,
    /// There are more of them.
    is_cut: Option<String>,
    none: String,
    /// Empty when no suggestion has a category.
    categories: Vec<Category>,
}

#[derive(Serialize)]
struct Figure {
    label: String,
    value: String,
}

#[derive(Serialize)]
struct Stale {
    title: String,
    text: String,
    oldest_first: String,
}

/// As `components/actions/filters.html` takes it.
#[derive(Serialize)]
pub struct Filter {
    pub label: String,
    pub href: String,
    pub active: bool,
}

#[derive(Serialize)]
struct Category {
    name: String,
    line: String,
    /// Out of 100.
    accepted: f64,
    pending: f64,
    href: String,
    label: String,
}

pub fn load(answer: Answer, reader: &Reader, asked: &Asked) -> Queue {
    let id = reader.guild_id;
    let Answer {
        config,
        stats,
        mut queue,
        queue_truncated,
        category_stats,
        ..
    } = answer;
    let sort = Sort::named(asked.sort.as_deref());
    sort.apply(&mut queue);
    let sorted_by = |name: &str| address(id, "", &[("sort", name)]);
    let has_categories = category_stats.iter().any(|stats| stats.category.is_some());
    Queue {
        figures: figures(&stats),
        has_channel: config.channel_id.is_some(),
        settings: address(id, "/settings", &[]),
        stale: (stats.stale_pending > 0).then(|| Stale {
            title: text_with(
                "suggestions_advice_stale_title",
                &[("count", &stats.stale_pending.to_string())],
            ),
            text: text_with(
                "suggestions_advice_stale_desc",
                &[("days", &STALE_DAYS.to_string())],
            ),
            oldest_first: sorted_by("oldest"),
        }),
        quiet: (stats.last_created_at.is_some() && stats.created_recent == 0)
            .then(|| text_with("suggestions_advice_quiet_desc", &[("days", STATS_DAYS)])),
        sorts: Sort::ALL
            .into_iter()
            .map(|(each, name, label)| Filter {
                label: text(label),
                href: sorted_by(name),
                active: each == sort,
            })
            .collect(),
        is_cut: queue_truncated.then(|| {
            text_with(
                "suggestions_queue_truncated",
                &[
                    ("shown", &queue.len().to_string()),
                    ("total", &stats.pending.to_string()),
                ],
            )
        }),
        cards: queue.into_iter().map(|one| reader.card(one)).collect(),
        none: text(if stats.last_created_at.is_some() {
            "suggestions_queue_empty_desc"
        } else {
            "suggestions_empty_desc"
        }),
        categories: if has_categories {
            category_stats
                .iter()
                .map(|stats| Category::of(stats, id))
                .collect()
        } else {
            Vec::new()
        },
    }
}

fn figures(stats: &Stats) -> Vec<Figure> {
    let recent = |label: &str, value: String| Figure {
        label: text_with(label, &[("days", STATS_DAYS)]),
        value,
    };
    vec![
        Figure {
            label: text("suggestions_stat_pending"),
            value: number(stats.pending),
        },
        recent(
            "suggestions_stat_delay",
            stats.avg_response_hours.map_or_else(none, delay),
        ),
        recent(
            "suggestions_stat_acceptance",
            stats
                .acceptance_rate
                .map_or_else(none, |rate| percent(rate * 100.0, 0)),
        ),
        recent("suggestions_stat_created", number(stats.created_recent)),
    ]
}

fn none() -> String {
    "-".to_string()
}

fn delay(hours: f64) -> String {
    let counted = |label, count: f64| text_with(label, &[("count", &count.round().to_string())]);
    match hours {
        ..1.0 => text("suggestions_delay_under_hour"),
        1.0..48.0 => counted("suggestions_delay_hours", hours),
        _ => counted("suggestions_delay_days", hours / 24.0),
    }
}

impl Category {
    fn of(stats: &CategoryStats, guild_id: &str) -> Self {
        let name = stats
            .category
            .clone()
            .unwrap_or_else(|| text("suggestions_category_none"));
        let share = |count: i64| {
            if stats.total == 0 {
                0.0
            } else {
                (count as f64 / stats.total as f64 * 1000.0).round() / 10.0
            }
        };
        let category = stats.category.as_deref().unwrap_or(NO_CATEGORY);
        Self {
            line: text_with(
                "suggestions_categories_stats_line",
                &[
                    ("total", &stats.total.to_string()),
                    ("pending", &stats.pending.to_string()),
                    ("accepted", &stats.accepted.to_string()),
                ],
            ),
            accepted: share(stats.accepted),
            pending: share(stats.pending),
            href: address(guild_id, "/all", &[("category", category)]),
            label: text_with("suggestions_category_show", &[("name", &name)]),
            name,
        }
    }
}
