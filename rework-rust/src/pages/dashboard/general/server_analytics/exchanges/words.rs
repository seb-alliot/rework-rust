//! The words: those taking room in the talks against the period before, the
//! new ones and those going down, then the words used most. Compared as a
//! share of the whole, not to have everything rise on a busier server. They
//! need the following of words, an option of its own, anonymous.
use runique::prelude::*;

use crate::{drawing::chart_card::written_number, overview::Ask, tools::advanced};
use guild_analytics::conversation::rising_words;
use pages_core::dashboard::shared::{
    answers::route_answers::{query_in, read_answer},
    writing::translated_texts::{change_in, text, text_with},
};

/// What the bot answers to `/analytics/insights/words`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Rising {
    enabled: bool,
    has_data: bool,
    rising: Vec<Trend>,
    falling: Vec<Trend>,
    fresh: Vec<Trend>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Trend {
    word: String,
    count: f64,
    change: Option<f64>,
}

/// What `/analytics/advanced?section=words` answers.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Counted {
    enabled: bool,
    message_logging_enabled: bool,
    backfill: Option<Backfill>,
    top_words: Vec<Word>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Backfill {
    status: String,
    processed_messages: f64,
    total_messages: f64,
    error: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Word {
    word: String,
    count: f64,
}

/// What `components/analytics/words.html` shows.
#[derive(Serialize)]
pub struct Words {
    /// The bot didn't answer for the words going up and down.
    rising_failed: bool,
    /// Said instead of the three columns.
    rising_note: Option<String>,
    columns: Vec<Column>,
    cloud: Cloud,
}

#[derive(Serialize)]
struct Column {
    title: String,
    description: String,
    /// `up`, `new` or `down`.
    kind: &'static str,
    words: Vec<Line>,
}

#[derive(Serialize)]
struct Line {
    word: String,
    count: String,
    change: String,
}

/// The words used most, or why there are none.
#[derive(Serialize)]
struct Cloud {
    failed: bool,
    /// The words aren't followed: the button turns it on.
    disabled: Option<Disabled>,
    /// The bot reads the messages of old.
    backfill: Option<Progress>,
    /// It failed doing so.
    backfill_failed: Option<String>,
    /// Followed, nothing yet.
    accumulating: Option<String>,
    words: Vec<CloudWord>,
}

#[derive(Serialize)]
struct Disabled {
    description: String,
    /// Where to turn it on.
    enables: String,
}

#[derive(Serialize)]
struct Progress {
    text: String,
    /// In percent; `None` without a total.
    done: Option<f64>,
}

#[derive(Serialize)]
struct CloudWord {
    word: String,
    title: String,
    /// In rem.
    size: f64,
    opacity: f64,
}

pub async fn load(ask: &Ask<'_>) -> Words {
    let path = format!("/analytics/insights/words?{}", ask.settings.period_query());
    let (rising, counted) = tokio::join!(
        read_answer::<Rising>(async {
            rising_words::read(
                ask.visit.engine(),
                ask.visit.member.clone(),
                query_in(&path)?,
            )
            .await
        }),
        advanced::read::<Counted>(ask, "words"),
    );
    let rising_note = rising
        .as_ref()
        .filter(|rising| !rising.has_data)
        .map(|rising| {
            text(if rising.enabled {
                "anx_words_no_data"
            } else {
                "anx_words_disabled"
            })
        });
    let columns = rising
        .as_ref()
        .filter(|rising| rising.has_data)
        .map(|rising| {
            vec![
                trend_column(
                    "anx_words_rising",
                    "anx_words_rising_desc",
                    "up",
                    &rising.rising,
                ),
                trend_column(
                    "anx_words_fresh",
                    "anx_words_fresh_desc",
                    "new",
                    &rising.fresh,
                ),
                trend_column(
                    "anx_words_falling",
                    "anx_words_falling_desc",
                    "down",
                    &rising.falling,
                ),
            ]
        })
        .unwrap_or_default();
    Words {
        rising_failed: rising.is_none(),
        rising_note,
        columns,
        cloud: counted.map_or_else(
            || Cloud {
                failed: true,
                disabled: None,
                backfill: None,
                backfill_failed: None,
                accumulating: None,
                words: Vec::new(),
            },
            |counted| word_cloud(ask, counted),
        ),
    }
}

fn trend_column(title: &str, description: &str, kind: &'static str, words: &[Trend]) -> Column {
    Column {
        title: text(title),
        description: text(description),
        kind,
        words: words
            .iter()
            .map(|trend| Line {
                word: trend.word.clone(),
                count: written_number(trend.count),
                change: if kind == "new" {
                    text("anx_words_new_badge")
                } else {
                    trend.change.map_or_else(
                        || text("anx_delta_new"),
                        |change| change_in(change, "percent", "n"),
                    )
                },
            })
            .collect(),
    }
}

fn word_cloud(ask: &Ask<'_>, counted: Counted) -> Cloud {
    let logged = counted.message_logging_enabled;
    let mut cloud = Cloud {
        failed: false,
        disabled: None,
        backfill: None,
        backfill_failed: None,
        accumulating: None,
        words: Vec::new(),
    };
    let backfill = counted.backfill.as_ref();
    if !counted.enabled && counted.top_words.is_empty() {
        cloud.disabled = Some(Disabled {
            description: text(if logged {
                "an_adv_words_disabled_logged"
            } else {
                "an_adv_words_disabled_unlogged"
            }),
            enables: format!("{}/words/enable", ask.here),
        });
    } else if let Some(backfill) = backfill.filter(|backfill| backfill.status == "IN_PROGRESS") {
        let done = written_number(backfill.processed_messages);
        let total = backfill.total_messages;
        cloud.backfill = Some(Progress {
            text: if total > 0.0 {
                text_with(
                    "an_adv_backfill_progress_total",
                    &[("done", &done), ("total", &written_number(total))],
                )
            } else {
                text_with("an_adv_backfill_progress", &[("done", &done)])
            },
            done: (total > 0.0).then(|| {
                (backfill.processed_messages / total * 100.0)
                    .round()
                    .min(100.0)
            }),
        });
    } else if let Some(backfill) = backfill.filter(|backfill| backfill.status == "FAILED") {
        cloud.backfill_failed = Some(
            backfill
                .error
                .clone()
                .unwrap_or_else(|| text("an_adv_backfill_failed_desc")),
        );
    } else if counted.top_words.is_empty() {
        cloud.accumulating = Some(text(if logged {
            "an_adv_words_accumulating_logged"
        } else {
            "an_adv_words_accumulating_unlogged"
        }));
    } else {
        let most = counted
            .top_words
            .first()
            .map_or(1.0, |word| word.count)
            .max(1.0);
        cloud.words = counted
            .top_words
            .iter()
            .map(|word| {
                let share = word.count / most;
                CloudWord {
                    word: word.word.clone(),
                    title: text_with(
                        "an_adv_word_occurrences",
                        &[("count", &written_number(word.count))],
                    ),
                    size: ((0.75 + share * 1.15) * 100.0).round() / 100.0,
                    opacity: ((0.55 + share * 0.45) * 100.0).round() / 100.0,
                }
            })
            .collect();
    }
    cloud
}
