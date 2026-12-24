//! The invitation against the others of the server.
use runique::prelude::*;

use super::{
    people::GHOSTS,
    resume::{Kpi, days_value, key_figure},
    views::Bar,
};
use crate::{list::optional_percent, saved::Details};
use pages_core::dashboard::shared::{
    people::shown_members::{MemberFiles, ShownMember},
    writing::translated_texts::{decimal, number, text, text_with},
};

#[derive(Serialize)]
pub(super) struct RankingView {
    pub(super) rank: String,
    pub(super) total: String,
    pub(super) share: String,
    pub(super) codes: Vec<RankedCode>,
}

#[derive(Serialize)]
pub(super) struct RankedCode {
    pub(super) rank: usize,
    pub(super) code: String,
    pub(super) joins: String,
    pub(super) href: String,
    pub(super) is_this: bool,
}

#[derive(Serialize)]
pub(super) struct RetentionView {
    kpis: Vec<Kpi>,
    survival: Vec<Bar>,
}

#[derive(Serialize)]
pub(super) struct QualityView {
    sampled: Option<String>,
    kpis: Vec<Kpi>,
    ghosts: Vec<Bar>,
    bots: Option<String>,
    sanctioned: Vec<SanctionedRow>,
}

#[derive(Serialize)]
struct SanctionedRow {
    member: ShownMember,
    count: String,
}

pub(super) fn retention(details: &Details) -> Option<RetentionView> {
    let r = details.retention.as_ref()?;
    Some(RetentionView {
        kpis: vec![
            Kpi {
                tone: "success",
                ..key_figure(
                    "user-check",
                    "d7_inv_retention_rate",
                    optional_percent(r.retention_pct),
                    text_with(
                        "d7_inv_retention_ratio",
                        &[
                            ("stayed", &r.stayed.to_string()),
                            ("total", &r.total.to_string()),
                        ],
                    ),
                )
            },
            key_figure(
                "clock",
                "d7_inv_avg_lifetime",
                days_value(r.avg_lifetime_days),
                text_with(
                    "d7_inv_median_lifetime",
                    &[("value", &days_value(r.median_lifetime_days))],
                ),
            ),
            key_figure(
                "log-out",
                "d7_inv_same_day_leavers",
                number(r.same_day_leavers),
                optional_percent(r.same_day_leavers_pct),
            ),
            Kpi {
                tone: "danger",
                ..key_figure(
                    "user-minus",
                    "d7_inv_departures",
                    number(r.left),
                    text_with("d7_inv_total_joins", &[("count", &r.total.to_string())]),
                )
            },
        ],
        survival: [
            ("d1", "d7_inv_survival_d1"),
            ("d7", "d7_inv_survival_d7"),
            ("d30", "d7_inv_survival_d30"),
        ]
        .iter()
        .map(|(key, label)| {
            let bucket = r.survival.get(*key);
            let rate = bucket.and_then(|bucket| bucket.rate);
            Bar {
                label: text(label),
                value_label: match (rate, bucket) {
                    (Some(rate), Some(bucket)) => text_with(
                        "d7_inv_survival_value",
                        &[
                            ("pct", &decimal(rate, 1)),
                            ("eligible", &bucket.eligible.to_string()),
                        ],
                    ),
                    _ => text("d7_inv_survival_not_enough"),
                },
                percent: rate.unwrap_or_default().clamp(0.0, 100.0),
            }
        })
        .collect(),
    })
}

/// How far the invited are from the average member, in percent.
fn against_server(value: Option<f64>, server: Option<f64>) -> Option<i64> {
    let (value, server) = (value?, server?);
    (server != 0.0).then(|| ((value - server) / server * 100.0).round() as i64)
}

fn compared(delta: Option<i64>) -> (String, &'static str) {
    match delta {
        None => (text("d7_inv_no_comparison"), ""),
        Some(delta) => (
            text_with(
                "d7_inv_vs_guild",
                &[(
                    "delta",
                    &format!("{}{delta}", if delta > 0 { "+" } else { "" }),
                )],
            ),
            if delta >= 0 { "success" } else { "danger" },
        ),
    }
}

pub(super) fn quality(details: &Details, members: &MemberFiles) -> Option<QualityView> {
    let q = details.quality.as_ref()?;
    let (messages, messages_tone) = compared(against_server(q.avg_messages, q.guild_avg_messages));
    let (level, level_tone) = compared(against_server(q.avg_level, q.guild_avg_level));
    let average =
        |value: Option<f64>| value.map_or_else(|| "–".to_string(), |value| decimal(value, 1));
    Some(QualityView {
        sampled: q.sampled.then(|| {
            text_with(
                "d7_inv_quality_sampled",
                &[("count", &q.analyzed.to_string())],
            )
        }),
        kpis: vec![
            Kpi {
                hint_tone: messages_tone,
                ..key_figure(
                    "message-square",
                    "d7_inv_avg_messages",
                    average(q.avg_messages),
                    messages,
                )
            },
            Kpi {
                hint_tone: level_tone,
                ..key_figure("star", "d7_inv_avg_level", average(q.avg_level), level)
            },
            key_figure(
                "baby",
                "d7_inv_young_accounts",
                number(q.young_accounts),
                format!(
                    "{} · {}",
                    optional_percent(q.young_accounts_pct),
                    text("d7_inv_young_hint")
                ),
            ),
            Kpi {
                tone: "danger",
                ..key_figure(
                    "gavel",
                    "d7_inv_sanctioned",
                    number(q.sanctioned_members),
                    text_with(
                        "d7_inv_sanctions_total",
                        &[("count", &q.sanctions_count.to_string())],
                    ),
                )
            },
        ],
        ghosts: GHOSTS
            .iter()
            .filter_map(|(key, label)| {
                let count = q.ghost.get(*key).copied().filter(|count| *count > 0)?;
                let share = if q.analyzed > 0 {
                    (count as f64 / q.analyzed as f64 * 100.0).round()
                } else {
                    0.0
                };
                Some(Bar {
                    label: text(label),
                    value_label: format!("{count} ({share} %)"),
                    percent: share.min(100.0),
                })
            })
            .collect(),
        bots: (q.bots > 0)
            .then(|| text_with("d7_inv_bots_detected", &[("count", &q.bots.to_string())])),
        sanctioned: q
            .top_sanctioned
            .iter()
            .map(|row| SanctionedRow {
                member: members.show(&row.user_id, Some(&row.user_tag), None),
                count: number(row.count),
            })
            .collect(),
    })
}
