//! What the bot found in the past messages, as `_simulation_report.html` shows
//! it. The dates are written in the timezone of the browser, which the bot
//! answers.
mod bot_answers;
mod samples;

use chrono_tz::Tz;
use runique::prelude::*;

use bot_answers::{Answer, Day, Diff, Sample};
use pages_core::dashboard::shared::figures::tiles::KpiTile;
use pages_core::dashboard::shared::writing::{
    local_dates::{LocalDate, Written},
    translated_texts::{decimal, number, text, text_with},
};
use samples::ShownSample;

const MILLISECONDS_IN_DAY: i64 = 86_400_000;

/// The lowest bar of a day with something, in percent.
const LOWEST_BAR: f64 = 4.0;

#[derive(Serialize)]
pub struct Report {
    figures: Vec<KpiTile>,
    /// What the draft changes to the rule in service; empty without it.
    compared: String,
    is_blocking_more: bool,
    is_approximate: bool,
    /// Empty when every message was read.
    truncated: String,
    /// Empty when the messages kept go back far enough.
    coverage: String,
    duration: String,
    bars: Vec<ShownDay>,
    first_day: String,
    last_day: String,
    channels: Vec<Top>,
    authors: Vec<Top>,
    /// One without the comparison, else three.
    lists: Vec<List>,
}

#[derive(Serialize)]
struct ShownDay {
    title: String,
    height: String,
}

/// A line of `bar_list`.
#[derive(Serialize)]
struct Top {
    label: String,
    sub: String,
    value_label: String,
    percent: String,
    color: &'static str,
}

#[derive(Serialize)]
struct List {
    id: &'static str,
    label: String,
    /// Empty for none.
    badge: String,
    samples: Vec<ShownSample>,
}

impl Report {
    /// `has_allowed_words`: the rule takes words that always pass.
    pub fn of(answer: Answer, guild_id: &str, has_allowed_words: bool) -> Self {
        let zone = answer.timezone.parse::<Tz>().unwrap_or(Tz::UTC);
        let Answer { draft, diff, .. } = answer;
        let per_day = draft.matched as f64 / answer.window.days.max(1) as f64;
        let figure = |label: &str, value: i64, hint: String| KpiTile {
            label: text(label),
            value: number(value),
            hint,
        };
        let figures = vec![
            figure(
                "sim_kpi_matched",
                draft.matched,
                text_with("sim_kpi_share", &[("share", &decimal(draft.share, 2))]),
            ),
            figure(
                "sim_kpi_authors",
                draft.authors,
                text_with("sim_kpi_per_day", &[("count", &decimal(per_day, 1))]),
            ),
            figure(
                "sim_kpi_false_positives",
                draft.false_positive_hints,
                text("sim_kpi_false_positives_hint"),
            ),
            figure(
                "sim_kpi_scanned",
                answer.scanned,
                text_with("sim_kpi_exempted", &[("count", &number(answer.exempted))]),
            ),
        ];
        let current = answer.baseline.map_or(0, |baseline| baseline.matched);
        let compared = diff.as_ref().map_or_else(String::new, |diff| {
            text_with(
                "sim_diff_body",
                &[
                    ("added", &number(diff.added)),
                    ("removed", &number(diff.removed)),
                    ("current", &number(current)),
                ],
            )
        });
        let truncated = if answer.truncated {
            text_with("sim_truncated", &[("count", &number(answer.scanned))])
        } else {
            String::new()
        };
        let window = &answer.window;
        let coverage = window
            .first_message_at
            .filter(|first| {
                let missing = (*first - window.from).num_milliseconds();
                !answer.truncated && missing > MILLISECONDS_IN_DAY
            })
            .map_or_else(String::new, |first| {
                let date = LocalDate::of(&first, Written::Moment, &zone).written();
                text_with("sim_coverage", &[("date", &date)])
            });
        let day = |day: Option<&Day>| {
            day.map_or_else(String::new, |day| {
                LocalDate::of_day(&day.date, Written::ShortDay, &Tz::UTC).written()
            })
        };
        let is_blocking_more = diff.as_ref().is_some_and(|diff| diff.added > 0);
        Self {
            figures,
            compared,
            is_blocking_more,
            is_approximate: answer.approximate,
            truncated,
            coverage,
            duration: text_with(
                "sim_by_day_desc",
                &[("ms", &answer.duration_ms.to_string())],
            ),
            first_day: day(draft.by_day.first()),
            last_day: day(draft.by_day.last()),
            bars: bars(&draft.by_day),
            channels: tops(
                draft
                    .top_channels
                    .into_iter()
                    .map(|one| (format!("#{}", one.name), one.count, String::new())),
            ),
            authors: tops(draft.top_authors.into_iter().map(|one| {
                let sub = if one.is_staff {
                    text("sim_staff")
                } else {
                    String::new()
                };
                (one.name, one.count, sub)
            })),
            lists: lists(
                draft.matched,
                draft.samples,
                diff,
                &|sample, may_be_allowed| {
                    sample.shown(guild_id, &zone, has_allowed_words && may_be_allowed)
                },
            ),
        }
    }
}

fn bars(days: &[Day]) -> Vec<ShownDay> {
    let most = days.iter().map(|day| day.count).max().unwrap_or(0).max(1);
    days.iter()
        .map(|day| {
            let date = LocalDate::of_day(&day.date, Written::ShortDay, &Tz::UTC).written();
            let height = if day.count == 0 {
                0.0
            } else {
                (day.count as f64 / most as f64 * 100.0).max(LOWEST_BAR)
            };
            ShownDay {
                title: format!("{date} : {}", day.count),
                height: format!("{height:.2}"),
            }
        })
        .collect()
}

fn tops(items: impl Iterator<Item = (String, i64, String)>) -> Vec<Top> {
    let items: Vec<_> = items.collect();
    let most = items.iter().map(|item| item.1).max().unwrap_or(0).max(1);
    items
        .into_iter()
        .map(|(label, count, sub)| Top {
            label,
            sub,
            value_label: number(count),
            percent: format!("{:.2}", count as f64 / most as f64 * 100.0),
            color: "",
        })
        .collect()
}

fn lists(
    matched: i64,
    samples: Vec<Sample>,
    diff: Option<Diff>,
    shown: &dyn Fn(Sample, bool) -> ShownSample,
) -> Vec<List> {
    let list = |id: &'static str, count: i64, samples: Vec<Sample>| List {
        id,
        label: text(&format!("sim_tab_{id}")),
        badge: if count == 0 {
            String::new()
        } else {
            number(count)
        },
        // What the draft no longer blocks already passes.
        samples: samples
            .into_iter()
            .map(|sample| shown(sample, id != "removed"))
            .collect(),
    };
    let mut lists = vec![list("all", matched, samples)];
    if let Some(diff) = diff {
        lists.push(list("added", diff.added, diff.added_samples));
        lists.push(list("removed", diff.removed, diff.removed_samples));
    }
    lists
}
