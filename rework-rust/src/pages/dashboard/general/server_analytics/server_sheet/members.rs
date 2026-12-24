//! Who wears the tag of the server, against everyone else.
use runique::prelude::*;

use super::{
    Opened, Wearer,
    answer::{Group, Insights},
    day_bars,
};
use crate::drawing::{chart_card::written_number, parts::share_of};
use pages_core::dashboard::shared::{
    figures::{charts::Chart, measures::Figure},
    writing::translated_texts::{decimal, percent, text, text_with},
};

/// Between the two, both groups do the same.
const SIMILAR: std::ops::Range<f64> = 0.85..1.15;

#[derive(Serialize)]
pub struct MembersTab {
    /// `None` when the bot didn't answer.
    figures: Option<Vec<Figure>>,
    /// Empty when nobody wears the tag any more.
    comparisons: Vec<Comparison>,
    activity: Option<Chart>,
    wearers: Vec<Wearer>,
}

#[derive(Serialize)]
struct Comparison {
    label: String,
    holders: String,
    others: String,
    verdict: String,
    /// `success`, `danger`, or empty when there is nothing to make of it.
    tone: &'static str,
}

/// A measure of the two groups.
struct Compared {
    label: &'static str,
    read: fn(&Group) -> f64,
    format: fn(f64) -> String,
    higher_is_worse: bool,
}

const COMPARED: [Compared; 5] = [
    Compared {
        label: "svdx_cmp_messages",
        read: |group| per_member(group, group.messages),
        format: tenths_text,
        higher_is_worse: false,
    },
    Compared {
        label: "svdx_cmp_active",
        read: |group| per_member(group, group.active) * 100.0,
        format: |value| percent(value, 0),
        higher_is_worse: false,
    },
    Compared {
        label: "svdx_cmp_voice",
        read: |group| per_member(group, group.voice_minutes),
        format: |value| format!("{} min", decimal(value, 0)),
        higher_is_worse: false,
    },
    Compared {
        label: "svdx_cmp_toxic",
        read: |group| share_of(group.toxic, group.analyzed),
        format: |value| percent(value, 1),
        higher_is_worse: true,
    },
    Compared {
        label: "svdx_cmp_sanctions",
        read: |group| per_member(group, group.sanctions) * 100.0,
        format: tenths_text,
        higher_is_worse: true,
    },
];

fn per_member(group: &Group, value: f64) -> f64 {
    if group.members > 0.0 {
        value / group.members
    } else {
        0.0
    }
}

fn tenths_text(value: f64) -> String {
    decimal(value, 1)
}

impl MembersTab {
    pub fn of(opened: &Opened<'_>, insights: Option<&Insights>) -> Self {
        let compared = insights.filter(|insights| insights.holders.members > 0.0);
        Self {
            figures: insights.map(figures),
            comparisons: compared
                .map(|insights| {
                    COMPARED
                        .iter()
                        .map(|measure| measure.comparison(&insights.holders, &insights.others))
                        .collect()
                })
                .unwrap_or_default(),
            activity: compared.map(|insights| {
                let days = insights.activity_by_day.iter();
                day_bars(
                    "svdx_activity_series",
                    days.map(|day| (day.date.clone(), day.holders)),
                )
            }),
            wearers: opened
                .answer
                .tag_holders
                .members
                .iter()
                .map(|holder| Wearer::of(opened, holder))
                .collect(),
        }
    }
}

fn figures(insights: &Insights) -> Vec<Figure> {
    let (holders, movement) = (&insights.holders, &insights.movement);
    let shared = insights.overlap.shared;
    vec![
        Figure::new("svdx_kpi_holders", written_number(holders.members)).hint(text_with(
            "svdx_kpi_holders_hint",
            &[("active", &written_number(holders.active))],
        )),
        Figure::new("svdx_kpi_joined", written_number(movement.joined30d))
            .hint(text("svdx_kpi_joined_hint")),
        Figure::new("svdx_kpi_left", written_number(movement.left30d)).hint(text_with(
            "svdx_kpi_left_hint",
            &[("total", &written_number(movement.left_total))],
        )),
        Figure::new(
            "svdx_kpi_overlap",
            shared.map_or_else(|| "-".to_string(), written_number),
        )
        .hint(if shared.is_some() {
            let share = insights.overlap.share.unwrap_or_default() * 100.0;
            text_with("svdx_kpi_overlap_hint", &[("share", &tenths_text(share))])
        } else {
            text("svdx_kpi_overlap_unknown")
        }),
    ]
}

impl Compared {
    fn comparison(&self, holders: &Group, others: &Group) -> Comparison {
        let (holders, others) = ((self.read)(holders), (self.read)(others));
        let (verdict, tone) = self.verdict(holders, others);
        Comparison {
            label: text(self.label),
            holders: (self.format)(holders),
            others: (self.format)(others),
            verdict,
            tone,
        }
    }

    fn verdict(&self, holders: f64, others: f64) -> (String, &'static str) {
        let tone = |is_higher: bool| {
            if is_higher == self.higher_is_worse {
                "danger"
            } else {
                "success"
            }
        };
        if holders == 0.0 && others == 0.0 {
            return ("-".to_string(), "");
        }
        if others == 0.0 {
            return (text("svdx_only_them"), tone(true));
        }
        let ratio = holders / others;
        if SIMILAR.contains(&ratio) {
            return (text("svdx_similar"), "");
        }
        let said = if ratio > 1.0 {
            text_with("svdx_times_more", &[("ratio", &tenths_text(ratio))])
        } else {
            let less = 1.0 / ratio.max(0.01);
            text_with("svdx_times_less", &[("ratio", &tenths_text(less))])
        };
        (said, tone(ratio > 1.0))
    }
}
