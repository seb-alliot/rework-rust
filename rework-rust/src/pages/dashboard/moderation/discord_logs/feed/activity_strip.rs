//! The strip above the list: how much happened, and the period to pick.
use runique::{
    chrono::{Datelike, TimeDelta},
    prelude::*,
};

use super::{
    PATH,
    address::{Address, Length},
    part_names::{full_name_of, label_of},
};
use base_writing::journal_texts::translated;
use guild_discord_logs::journal::{activity::Activity, periods::MOST_DAYS};
use tools::{
    page::page_links::link_to,
    writing::{
        clock::{Clock, short_day},
        translated_texts::{labeled, number, signed, text, text_with},
    },
};

/// Above it, a phone only has room for the number of the day.
const MOST_NAMED: usize = 8;
/// Below it, a bar isn't seen.
const SHORTEST_BAR: i64 = 8;

/// As `components/logs/activity_strip.html` takes it.
#[derive(Serialize)]
pub struct Strip {
    label: String,
    total: String,
    unit: String,
    people: String,
    comparison: String,
    peak: Option<String>,
    period: ShownPeriod,
    parts: Vec<ShownPart>,
}

#[derive(Serialize)]
struct ShownPart {
    label: String,
    short: String,
    tip: String,
    count: String,
    bar: i64,
    address: String,
    is_on: bool,
}

#[derive(Serialize)]
struct ShownPeriod {
    label: String,
    is_whole: bool,
    whole_address: String,
    choices: Vec<PeriodChoice>,
    is_custom: bool,
    address: String,
    state: Vec<Field>,
    from: Option<String>,
    to: Option<String>,
    oldest: String,
    today: String,
}

#[derive(Serialize)]
struct PeriodChoice {
    label: String,
    hint: String,
    address: String,
    is_on: bool,
}

/// A hidden field of a form.
#[derive(Serialize)]
pub struct Field {
    pub name: &'static str,
    pub value: String,
}

pub fn hidden_fields(fields: Vec<(&'static str, String)>, left_out: &[&str]) -> Vec<Field> {
    fields
        .into_iter()
        .filter(|(name, _)| !left_out.contains(name))
        .map(|(name, value)| Field { name, value })
        .collect()
}

pub fn period_name(length: Length) -> String {
    match length {
        Length::Week => text("lgj_week"),
        Length::Month => text("lgj_period_30"),
        Length::Quarter => text("lgj_period_90"),
        Length::Between(from, to) => format!("{} → {}", short_day(from), short_day(to)),
    }
}

/// `+12 % vs …`
fn comparison(activity: &Activity, length: Length) -> String {
    let previous = activity.previous_total;
    if previous <= 0 {
        return text("lgj_no_comparison");
    }
    let change = (activity.total - previous) as f64 / previous as f64 * 100.0;
    let change = change.round() as i64;
    let sign = if change == 0 { "+" } else { "" };
    let before = text(match length {
        Length::Week => "lgj_prev_7",
        Length::Month => "lgj_prev_30",
        Length::Quarter => "lgj_prev_90",
        Length::Between(..) => "lgj_prev_custom",
    });
    format!("{sign}{} % {before}", signed(change))
}

impl Strip {
    pub fn of(activity: &Activity, address: &Address, guild_id: &str, clock: &Clock) -> Self {
        let source = address.view.source;
        let unit = activity.granularity;
        let picked = address.view.day.as_deref();
        let highest = activity.buckets.iter().map(|part| part.count).max();
        let highest = highest.unwrap_or(0).max(1);
        let has_many = activity.buckets.len() > MOST_NAMED;
        let parts = activity.buckets.iter().map(|bucket| {
            let is_on = picked == Some(bucket.key.as_str());
            let label = label_of(&bucket.part, unit, clock);
            let when = full_name_of(&bucket.part, unit, clock);
            let count = number(bucket.count);
            let mut tip = labeled(
                &when,
                format!("{count} {}", text(source.unit(bucket.count))),
            );
            if let Some(module) = bucket.top_module.as_ref().filter(|_| bucket.count > 0) {
                tip.push_str(" · ");
                tip.push_str(&text_with("lgj_mostly", &[("module", &translated(module))]));
            }
            let bar = (bucket.count * 100 + highest / 2) / highest;
            ShownPart {
                short: if has_many {
                    clock.date(&bucket.part.from).day().to_string()
                } else {
                    label.clone()
                },
                label,
                tip,
                count,
                bar: if bucket.count > 0 {
                    bar.max(SHORTEST_BAR)
                } else {
                    0
                },
                address: address.with(guild_id, |address| {
                    address.view.day = (!is_on).then(|| bucket.key.clone());
                }),
                is_on,
            }
        });
        let peak = activity.buckets.iter().find(|bucket| {
            activity.peak_bucket_key.as_deref() == Some(bucket.key.as_str()) && bucket.count > 0
        });
        let peak = peak.map(|bucket| {
            let when = label_of(&bucket.part, unit, clock);
            match activity.peak_hour {
                Some(hour) => {
                    text_with("lgj_peak_at", &[("when", &when), ("h", &hour.to_string())])
                }
                None => text_with("lgj_peak", &[("when", &when)]),
            }
        });
        let period = period_name(address.view.length);
        Self {
            label: text_with("lgj_activity_label", &[("period", &period)]),
            total: number(activity.total),
            unit: text(source.unit(activity.total)),
            people: text_with("lgj_n_people", &[("n", &number(activity.people))]),
            comparison: comparison(activity, address.view.length),
            peak,
            parts: parts.collect(),
            period: ShownPeriod::of(period, picked.is_none(), address, guild_id, clock),
        }
    }
}

impl ShownPeriod {
    fn of(label: String, is_whole: bool, address: &Address, guild_id: &str, clock: &Clock) -> Self {
        let length = address.view.length;
        let dates = match length {
            Length::Between(from, to) => Some((from.to_string(), to.to_string())),
            _ => None,
        };
        let choices = [
            (Length::Week, "lgj_period_7", "lgj_per_day"),
            (Length::Month, "lgj_period_30", "lgj_per_week"),
            (Length::Quarter, "lgj_period_90", "lgj_per_week"),
        ];
        let today = clock.today();
        Self {
            label,
            is_whole,
            whole_address: address.with(guild_id, |address| address.view.day = None),
            choices: choices
                .into_iter()
                .map(|(choice, label, hint)| PeriodChoice {
                    label: text(label),
                    hint: text(hint),
                    address: address.with(guild_id, |address| {
                        address.view.length = choice;
                        address.view.day = None;
                    }),
                    is_on: choice == length,
                })
                .collect(),
            is_custom: dates.is_some(),
            address: link_to(guild_id, PATH),
            state: hidden_fields(address.fields(), &["p", "from", "to", "day"]),
            from: dates.as_ref().map(|(from, _)| from.clone()),
            to: dates.map(|(_, to)| to),
            oldest: (today - TimeDelta::days(MOST_DAYS)).to_string(),
            today: today.to_string(),
        }
    }
}
