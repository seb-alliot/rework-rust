//! The advanced reading of the moderation, over the bot's own window: who
//! offends again, the sanctions against the messages, the bans to clean, the
//! load of each moderator, the age of the sanctioned accounts, the invitations
//! that bring trouble, and the hours when it happens.
mod bot_answers;

use runique::prelude::*;

use bot_answers::{Answer, Hour, Recidivism, Source, Week};
use dashboard_frame::people::shown_members::MemberFiles;
use server_analytics_frame::{
    advanced,
    drawing::{
        chart_card::written_number,
        tenures::{Tenure, split},
    },
    invitations::{invite_sheet, shown_code},
    overview::Ask,
};
use tools::writing::translated_texts::{text, text_with};

/// The ages of account the bot counts, in its order, their names, and how worrying.
const AGES: [(&str, &str, &str); 4] = [
    ("<30j", "an_adv_age_under_30d", "high"),
    ("30-180j", "an_adv_age_30_180d", "mid"),
    ("180j-1an", "an_adv_age_180d_1y", "low"),
    ("1an+", "an_adv_age_over_1y", "low"),
];

/// The days of the grid, from Monday: the bot numbers them from 1.
const DAYS: [&str; 7] = [
    "an_adv_dow_mon",
    "an_adv_dow_tue",
    "an_adv_dow_wed",
    "an_adv_dow_thu",
    "an_adv_dow_fri",
    "an_adv_dow_sat",
    "an_adv_dow_sun",
];

/// What `components/analytics/moderation_advanced.html` shows.
#[derive(Serialize)]
pub struct ModerationAdvanced {
    recidivism: String,
    /// `success`, `warning`, `error`; none without a rate.
    recidivism_tone: &'static str,
    recidivism_detail: String,
    /// The last week, then every week as a bar; none without any.
    pressure: Option<Pressure>,
    cleanable_bans: String,
    moderators: Vec<Moderator>,
    ages: Vec<Tenure>,
    sources: Vec<SourceShown>,
    hours: Vec<usize>,
    days: Vec<DayRow>,
}

#[derive(Serialize)]
struct Pressure {
    current: String,
    weeks: Vec<WeekBar>,
}

#[derive(Serialize)]
struct WeekBar {
    /// In percent of the tallest.
    height: f64,
    title: String,
}

#[derive(Serialize)]
struct Moderator {
    name: String,
    /// Their file, for who may see it.
    file: Option<String>,
    count: String,
    percent: f64,
}

#[derive(Serialize)]
struct SourceShown {
    code: String,
    href: Option<String>,
    ratio: String,
    rate: String,
    /// `error`, `warning` or `plain`.
    tone: &'static str,
}

#[derive(Serialize)]
struct DayRow {
    label: String,
    cells: Vec<HourCell>,
}

#[derive(Serialize)]
struct HourCell {
    /// From 0, nothing, to 4, the most.
    level: u8,
    title: String,
}

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>, members: &MemberFiles<'_>) -> Option<ModerationAdvanced> {
    let answer: Answer = advanced::read(ask, "moderation").await?;
    let recidivism = &answer.recidivism;
    let most_load = answer
        .moderator_load
        .first()
        .map_or(1.0, |load| load.count.max(1.0));
    let guild_id = ask.visit.guild_id();
    Some(ModerationAdvanced {
        recidivism: recidivism.rate.map_or_else(
            || "-".to_string(),
            |rate| format!("{}%", written_number(rate)),
        ),
        recidivism_tone: match recidivism.rate {
            Some(rate) if rate > 50.0 => "error",
            Some(rate) if rate > 25.0 => "warning",
            Some(_) => "success",
            None => "plain",
        },
        recidivism_detail: recidivism_detail(recidivism),
        pressure: pressure(&answer.pressure),
        cleanable_bans: written_number(answer.cleanable_bans),
        moderators: answer
            .moderator_load
            .iter()
            .map(|load| {
                let shown = members.show(&load.user_id, load.tag.as_deref(), None);
                Moderator {
                    name: shown.name,
                    file: shown.file,
                    count: written_number(load.count),
                    percent: load.count / most_load * 100.0,
                }
            })
            .collect(),
        ages: split(
            AGES.iter()
                .map(|(key, name, level)| {
                    (
                        text_with("an_adv_account_age_bucket", &[("bucket", &text(name))]),
                        answer
                            .account_age_buckets
                            .get(*key)
                            .copied()
                            .unwrap_or_default(),
                        *level,
                    )
                })
                .collect(),
        ),
        sources: answer
            .toxic_sources
            .iter()
            .filter(|source| source.sanctioned > 0.0)
            .map(|source| source_shown(source, guild_id))
            .collect(),
        hours: (0..24).collect(),
        days: day_rows(&answer.hot_hours),
    })
}

fn recidivism_detail(recidivism: &Recidivism) -> String {
    let mut detail = text_with(
        "an_adv_recidivism_detail",
        &[
            ("recidivists", &written_number(recidivism.recidivists)),
            ("total", &written_number(recidivism.first_warned)),
        ],
    );
    if let Some(days) = recidivism.avg_days_to_next {
        detail.push(' ');
        detail.push_str(&text_with(
            "an_adv_recidivism_avg_days",
            &[("days", &written_number(days))],
        ));
    }
    detail
}

fn pressure(weeks: &[Week]) -> Option<Pressure> {
    let last = weeks.last()?;
    let tallest = weeks.iter().map(|week| week.per1000).fold(0.01, f64::max);
    Some(Pressure {
        current: written_number(last.per1000),
        weeks: weeks
            .iter()
            .map(|week| WeekBar {
                height: (week.per1000 / tallest * 100.0).max(4.0),
                title: text_with(
                    "an_adv_pressure_bar",
                    &[
                        ("week", &week.week),
                        ("per1000", &written_number(week.per1000)),
                        ("sanctions", &written_number(week.sanctions)),
                    ],
                ),
            })
            .collect(),
    })
}

fn source_shown(source: &Source, guild_id: &str) -> SourceShown {
    SourceShown {
        code: shown_code(&source.invite_code),
        href: invite_sheet(guild_id, &source.invite_code),
        ratio: text_with(
            "an_adv_toxic_ratio",
            &[
                ("sanctioned", &written_number(source.sanctioned)),
                ("invited", &written_number(source.invited)),
            ],
        ),
        rate: format!("{}%", written_number(source.rate_pct)),
        tone: if source.rate_pct > 30.0 {
            "error"
        } else if source.rate_pct > 10.0 {
            "warning"
        } else {
            "plain"
        },
    }
}

fn day_rows(hot_hours: &[Hour]) -> Vec<DayRow> {
    let most = hot_hours.iter().map(|hour| hour.count).fold(1.0, f64::max);
    let mut counts: HashMap<(usize, usize), f64> = HashMap::with_capacity(hot_hours.len());
    for hot in hot_hours {
        counts
            .entry((hot.dow as usize, hot.hour as usize))
            .or_insert(hot.count);
    }
    DAYS.iter()
        .enumerate()
        .map(|(at, day)| {
            let label = text(day);
            DayRow {
                cells: (0..24)
                    .map(|hour| {
                        let count = counts.get(&(at + 1, hour)).copied().unwrap_or_default();
                        HourCell {
                            level: heat(count, most),
                            title: text_with(
                                "an_adv_hot_hours_cell",
                                &[
                                    ("day", &label),
                                    ("hour", &hour.to_string()),
                                    ("count", &written_number(count)),
                                ],
                            ),
                        }
                    })
                    .collect(),
                label,
            }
        })
        .collect()
}

/// How dark a cell is: by quarters of the most.
pub fn heat(count: f64, most: f64) -> u8 {
    if count == 0.0 || most == 0.0 {
        return 0;
    }
    let ratio = count / most;
    if ratio > 0.75 {
        4
    } else if ratio > 0.5 {
        3
    } else if ratio > 0.25 {
        2
    } else {
        1
    }
}
