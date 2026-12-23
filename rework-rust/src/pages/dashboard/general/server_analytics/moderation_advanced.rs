//! The advanced reading of the moderation, over the bot's own window: who
//! offends again, the sanctions against the messages, the bans to clean, the
//! load of each moderator, the age of the sanctioned accounts, the invitations
//! that bring trouble, and the hours when it happens.
use runique::prelude::*;

use super::{
    advanced,
    chart_card::written_number,
    churn::{Tenure, split},
    cohorts::invite_sheet,
    overview::Ask,
};
use crate::pages::dashboard::shared::{
    shown_members::MemberFiles,
    translated_texts::{text, text_with},
};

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

/// `/analytics/advanced?section=moderation`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    pressure: Vec<Week>,
    recidivism: Recidivism,
    moderator_load: Vec<Load>,
    hot_hours: Vec<Hour>,
    account_age_buckets: HashMap<String, f64>,
    toxic_sources: Vec<Source>,
    cleanable_bans: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Week {
    week: String,
    per1000: f64,
    sanctions: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Recidivism {
    first_warned: f64,
    recidivists: f64,
    rate: Option<f64>,
    avg_days_to_next: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Load {
    user_id: String,
    tag: Option<String>,
    count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Hour {
    dow: f64,
    hour: f64,
    count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Source {
    invite_code: String,
    invited: f64,
    sanctioned: f64,
    rate_pct: f64,
}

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
    let tallest = answer
        .pressure
        .iter()
        .map(|week| week.per1000)
        .fold(0.01, f64::max);
    let most_load = answer
        .moderator_load
        .first()
        .map_or(1.0, |load| load.count.max(1.0));
    let most_hot = answer
        .hot_hours
        .iter()
        .map(|hour| hour.count)
        .fold(1.0, f64::max);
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
        recidivism_detail: detail,
        pressure: answer.pressure.last().map(|last| Pressure {
            current: written_number(last.per1000),
            weeks: answer
                .pressure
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
        }),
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
            .map(|source| SourceShown {
                code: source.invite_code.clone(),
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
            })
            .collect(),
        hours: (0..24).collect(),
        days: DAYS
            .iter()
            .enumerate()
            .map(|(at, day)| {
                let label = text(day);
                DayRow {
                    cells: (0..24)
                        .map(|hour| {
                            let count = answer
                                .hot_hours
                                .iter()
                                .find(|hot| hot.dow as usize == at + 1 && hot.hour as usize == hour)
                                .map_or(0.0, |hot| hot.count);
                            HourCell {
                                level: heat(count, most_hot),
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
            .collect(),
    })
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
