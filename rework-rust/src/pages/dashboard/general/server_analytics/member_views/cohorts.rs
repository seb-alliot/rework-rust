//! Cohorts: of the members who came each week, the share still active the
//! weeks after. Under it, the advanced reading of the bot: the members back
//! after an absence, the retention by invitation, the cohorts at 1, 7 and 30
//! days.
use runique::prelude::*;

use crate::{
    drawing::chart_card::{day_and_month, written_number},
    overview::Ask,
    tools::advanced,
};
use guild_analytics::headcount::newcomer_cohorts;
use pages_core::dashboard::shared::{
    answers::route_answers::{query_in, read_answer},
    page::page_links::link_to,
    writing::translated_texts::{percent, text_with},
};

/// What the advanced reading puts in place of a missing invitation code.
const UNKNOWN_INVITE: &str = "inconnu";

/// What the bot answers to `/analytics/audience/cohorts`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    weeks: usize,
    channel_ignored: bool,
    cohorts: Vec<Cohort>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Cohort {
    week: String,
    size: f64,
    retention: Vec<Option<f64>>,
}

/// `/analytics/advanced?section=retention`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RetentionAnswer {
    cohorts: Vec<Week>,
    returning_members: f64,
    retention_by_source: Vec<Source>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Week {
    week: String,
    joined: f64,
    d1: Option<f64>,
    d7: Option<f64>,
    d30: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Source {
    invite_code: String,
    inviter_tag: Option<String>,
    joined: f64,
    retention_rate: f64,
}

/// What `components/analytics/cohorts.html` shows; each half is absent when
/// the bot didn't answer it.
#[derive(Serialize)]
pub struct Cohorts {
    table: Option<Table>,
    retention: Option<Retention>,
    /// Where asking again leads.
    retry: String,
}

#[derive(Serialize)]
struct Table {
    channel_ignored: bool,
    /// `S0`, `S1`…
    columns: Vec<String>,
    rows: Vec<Row>,
    /// The retention of every cohort, weighted by its size; none without one.
    average: Vec<String>,
}

#[derive(Serialize)]
struct Row {
    week: String,
    size: String,
    cells: Vec<Cell>,
}

#[derive(Serialize)]
struct Cell {
    text: String,
    /// How much of the main colour fills it, in percent; none when empty.
    strength: Option<i64>,
    /// Too dark for the usual text.
    is_strong: bool,
}

#[derive(Serialize)]
struct Retention {
    returning: String,
    sources: Vec<SourceShown>,
    weeks: Vec<WeekShown>,
}

#[derive(Serialize)]
struct SourceShown {
    code: String,
    /// The sheet of the invitation, when its code is known.
    href: Option<String>,
    invited_by: Option<String>,
    joined: String,
    rate: Rate,
}

#[derive(Serialize)]
struct WeekShown {
    week: String,
    joined: String,
    /// At 1, 7 and 30 days; none when too recent.
    rates: Vec<Option<Rate>>,
}

/// A share and how good it is.
#[derive(Serialize)]
pub struct Rate {
    text: String,
    /// `success`, `warning` or `error`.
    tone: &'static str,
}

impl Rate {
    /// From 70 % good, from 40 % fair.
    pub fn of(value: f64) -> Self {
        Self {
            text: format!("{}%", written_number(value)),
            tone: if value >= 70.0 {
                "success"
            } else if value >= 40.0 {
                "warning"
            } else {
                "error"
            },
        }
    }
}

/// The sheet of the invitation `code`, when the bot knows it.
pub fn invite_sheet(guild_id: &str, code: &str) -> Option<String> {
    (!code.is_empty() && code != UNKNOWN_INVITE).then(|| {
        format!(
            "{}?invite={}",
            link_to(guild_id, "/invitations"),
            urlencoding::encode(code)
        )
    })
}

pub async fn load(ask: &Ask<'_>) -> Cohorts {
    let path = format!("/analytics/audience/cohorts?{}", ask.settings.query());
    let (table, retention) = tokio::join!(
        read_answer::<Answer>(async {
            newcomer_cohorts::read(
                ask.visit.engine(),
                ask.visit.member.clone(),
                query_in(&path)?,
                ask.visit.request_to(&path),
            )
            .await
        }),
        advanced::read::<RetentionAnswer>(ask, "retention"),
    );
    let guild_id = ask.visit.guild_id();
    Cohorts {
        table: table.map(|answer| table_of(&answer)),
        retention: retention.map(|answer| Retention {
            returning: written_number(answer.returning_members),
            sources: answer
                .retention_by_source
                .iter()
                .map(|source| SourceShown {
                    code: source.invite_code.clone(),
                    href: invite_sheet(guild_id, &source.invite_code),
                    invited_by: source
                        .inviter_tag
                        .as_deref()
                        .filter(|tag| !tag.is_empty())
                        .map(|tag| text_with("an_adv_invited_by", &[("tag", tag)])),
                    joined: text_with(
                        "an_adv_joined_count",
                        &[("count", &written_number(source.joined))],
                    ),
                    rate: Rate::of(source.retention_rate),
                })
                .collect(),
            weeks: answer
                .cohorts
                .iter()
                .map(|week| WeekShown {
                    week: week.week.clone(),
                    joined: written_number(week.joined),
                    rates: [week.d1, week.d7, week.d30]
                        .into_iter()
                        .map(|rate| rate.map(Rate::of))
                        .collect(),
                })
                .collect(),
        }),
        retry: ask.settings.href("cohorts", &[]),
    }
}

fn table_of(answer: &Answer) -> Table {
    let whole = |value: f64| percent(value.round(), 0);
    Table {
        channel_ignored: answer.channel_ignored,
        columns: (0..answer.weeks).map(|week| format!("S{week}")).collect(),
        rows: answer
            .cohorts
            .iter()
            .map(|cohort| Row {
                week: day_and_month(&cohort.week),
                size: written_number(cohort.size),
                cells: cohort
                    .retention
                    .iter()
                    .map(|value| match value.filter(|_| cohort.size > 0.0) {
                        Some(value) => {
                            let strength = (8.0 + value.min(100.0) * 0.8).round() as i64;
                            Cell {
                                text: whole(value),
                                strength: Some(strength),
                                is_strong: strength > 55,
                            }
                        }
                        None => Cell {
                            text: String::new(),
                            strength: None,
                            is_strong: false,
                        },
                    })
                    .collect(),
            })
            .collect(),
        average: if answer.cohorts.is_empty() {
            Vec::new()
        } else {
            (0..answer.weeks)
                .map(|offset| {
                    let (weighted, size) = answer
                        .cohorts
                        .iter()
                        .filter(|cohort| cohort.size != 0.0)
                        .filter_map(|cohort| {
                            let value = cohort.retention.get(offset).copied().flatten()?;
                            Some((value * cohort.size, cohort.size))
                        })
                        .fold((0.0, 0.0), |sum, part| (sum.0 + part.0, sum.1 + part.1));
                    if size > 0.0 {
                        whole((weighted / size * 10.0).round() / 10.0)
                    } else {
                        String::new()
                    }
                })
                .collect()
        },
    }
}
