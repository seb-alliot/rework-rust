//! Moderation: the sanctions of the period, then, for the paid offers, their
//! trend by kind, the share of each moderator, the members sanctioned again
//! and what Discord's AutoMod stopped; under it, the audit: the kinds, the
//! most active moderators, the most sanctioned members, the last sanctions.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    chart_card::{SERIES, day_and_month, relative_delta, written_number},
    dates::instant,
    overview::{Ask, read_legacy_as},
};
use crate::guild::analytics::moderation_trends;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::pages::dashboard::{
    moderation::discord_logs::automod_triggers::{self, AutomodTriggers},
    shared::{
        charts::{Chart, Kind, Layer, Plot, Series, stacked},
        measures::{Change, Figure},
        shown_members::{MemberFiles, ShownMember},
        translated_texts::{change_in, date_and_time, decimal, duration, percent, text, text_with},
    },
};

/// The kinds of sanction, from the lightest: their place gives their colour.
const KINDS: [(&str, &str); 6] = [
    ("WARN", "anx_mod_warn"),
    ("TIMEOUT", "anx_mod_timeout"),
    ("KICK", "anx_mod_kick"),
    ("SOFTBAN", "anx_mod_softban"),
    ("TEMP_BAN", "anx_mod_tempban"),
    ("BAN", "anx_mod_ban"),
];
/// The lines of a list before « see more ».
const FIRST_LINES: usize = 5;
const TREND_COLOR: &str = "#f43f5e";

/// What the old `/analytics` says of the moderation.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Legacy {
    totals: Option<Totals>,
    moderation: Option<Standing>,
    top_moderators: Vec<TopModerator>,
    top_sanctioned_members: Vec<TopSanctioned>,
    recent_sanctions: Vec<Sanction>,
    daily_trend: Vec<Day>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Totals {
    sanctions: Option<f64>,
    warns: Option<f64>,
    kicks: Option<f64>,
    bans: Option<f64>,
    timeouts: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Standing {
    active_sanctions: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct TopModerator {
    user_id: String,
    moderator_tag: Option<String>,
    avatar_url: Option<String>,
    count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct TopSanctioned {
    target_user_id: String,
    target_tag: Option<String>,
    avatar_url: Option<String>,
    count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Sanction {
    target_user_id: String,
    target_tag: Option<String>,
    target_avatar_url: Option<String>,
    #[serde(rename = "type")]
    kind: String,
    reason: Option<String>,
    moderator_user_id: String,
    moderator_tag: Option<String>,
    moderator_avatar_url: Option<String>,
    created_at: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Day {
    date_key: String,
    sanctions: Option<f64>,
}

/// `/analytics/insights/moderation`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct TrendsAnswer {
    total: f64,
    previous_total: f64,
    by_type: ByType,
    moderators: Vec<Moderator>,
    recidivism: Recidivism,
    report_delay: Delay,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ByType {
    dates: Vec<String>,
    series: Vec<TypeSeries>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct TypeSeries {
    #[serde(rename = "type")]
    kind: String,
    values: Vec<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Moderator {
    user_id: String,
    name: Option<String>,
    count: f64,
    previous: f64,
    types: HashMap<String, f64>,
    share: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Recidivism {
    sanctioned: f64,
    rate: Option<f64>,
    previous_rate: Option<f64>,
    offenders: Vec<Offender>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Offender {
    user_id: String,
    name: Option<String>,
    count: f64,
    last: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Delay {
    reports: f64,
    median_sec: Option<f64>,
}

/// What `components/analytics/moderation.html` shows.
#[derive(Serialize)]
pub struct Moderation {
    figures: Vec<Figure>,
    /// For the paid offers.
    trends: Option<Trends>,
    /// They were asked and the bot didn't answer.
    trends_failed: bool,
    audit: Audit,
}

#[derive(Serialize)]
struct Trends {
    figures: Vec<Figure>,
    by_type: Option<Chart>,
    compare: bool,
    moderators: Vec<ModeratorRow>,
    offenders: Vec<OffenderRow>,
    /// What Discord's AutoMod stopped; none when the bot didn't say.
    automod: Option<AutomodTriggers>,
}

#[derive(Serialize)]
struct ModeratorRow {
    member: ShownMember,
    count: String,
    share: String,
    change: String,
    /// Read aloud in place of the bar.
    mix_label: String,
    mix: Vec<MixPart>,
}

#[derive(Serialize)]
struct MixPart {
    count: f64,
    color: &'static str,
    title: String,
}

#[derive(Serialize)]
struct OffenderRow {
    member: ShownMember,
    meta: String,
}

#[derive(Serialize)]
struct Audit {
    kinds: Vec<KindTile>,
    total: String,
    trend: Option<Chart>,
    moderators: Vec<Counted>,
    sanctioned: Vec<Counted>,
    recent: Vec<Recent>,
    /// The lines shown before « see more ».
    first_lines: usize,
}

/// A kind of sanction, its count and its arc of the ring.
#[derive(Serialize)]
struct KindTile {
    label: String,
    value: String,
    /// `warn`, `kick`, `ban` or `timeout`.
    tone: &'static str,
    /// The length of its arc and where it starts, out of 100.
    arc: f64,
    starts: f64,
}

/// A member and how many sanctions they gave or got.
#[derive(Serialize)]
struct Counted {
    member: ShownMember,
    /// As the first lines say it, then the number alone.
    label: String,
    count: String,
    /// What the search and the sorting read.
    name: String,
    volume: f64,
}

#[derive(Serialize)]
struct Recent {
    target: ShownMember,
    kind: String,
    /// `ban`, `kick`, `timeout`, `warn` or `other`.
    tone: &'static str,
    reason: String,
    date: String,
    moderator: ShownMember,
    name: String,
    volume: f64,
}

/// What the address says of the AutoMod's window.
pub type Asked = automod_triggers::Asked;

/// `None` when the bot didn't answer the old reading.
pub async fn load(
    ask: &Ask<'_>,
    asked: &Asked,
    members: &MemberFiles<'_>,
    is_free: bool,
) -> Option<Moderation> {
    let settings = ask.settings;
    let trends_path = format!("/analytics/insights/moderation?{}", settings.period_query());
    let trends = async {
        if is_free {
            (None, None)
        } else {
            tokio::join!(
                read_answer::<TrendsAnswer>(async {
                    moderation_trends::read(
                        ask.visit.engine(),
                        ask.visit.member.clone(),
                        query_in(&trends_path)?,
                    )
                    .await
                }),
                AutomodTriggers::ask_at(
                    ask.visit,
                    asked,
                    ask.zone,
                    settings.href("moderation", &[]),
                ),
            )
        }
    };
    let (legacy, (trends, automod)) = tokio::join!(read_legacy_as::<Legacy>(ask), trends);
    let legacy = legacy?;
    let sanctions = legacy
        .totals
        .as_ref()
        .and_then(|totals| totals.sanctions)
        .unwrap_or_default();
    let per_day = (sanctions / f64::from(settings.days().max(1)) * 10.0).round() / 10.0;
    Some(Moderation {
        figures: vec![
            Figure::new("anx_fact_sanctions", written_number(sanctions)),
            Figure::new(
                "anx_mod_active",
                written_number(
                    legacy
                        .moderation
                        .as_ref()
                        .and_then(|standing| standing.active_sanctions)
                        .unwrap_or_default(),
                ),
            )
            .hint(text("anx_mod_active_hint")),
            Figure::new("anx_mod_per_day", decimal(per_day, 1)),
            Figure::new(
                "anx_mod_moderators",
                written_number(legacy.top_moderators.len() as f64),
            )
            .hint(text("anx_mod_moderators_hint")),
        ],
        trends_failed: !is_free && trends.is_none(),
        trends: trends.map(|answer| trends_shown(&answer, automod, settings.compare, members)),
        audit: audit(&legacy, members, ask.zone),
    })
}

fn kind_label(kind: &str) -> String {
    KINDS
        .iter()
        .find(|(known, _)| *known == kind)
        .map_or_else(|| kind.to_string(), |(_, label)| text(label))
}

/// The place of a kind among the known ones; the first for another.
fn kind_place(kind: &str) -> usize {
    KINDS
        .iter()
        .position(|(known, _)| *known == kind)
        .unwrap_or_default()
}

fn trends_shown(
    answer: &TrendsAnswer,
    automod: Option<AutomodTriggers>,
    compare: bool,
    members: &MemberFiles<'_>,
) -> Trends {
    let recidivism = &answer.recidivism;
    let again = match (recidivism.rate, recidivism.previous_rate) {
        (Some(rate), Some(previous)) if compare && previous != 0.0 => {
            relative_delta(rate, previous).map(|delta| Change::percent(delta).inverted())
        }
        _ => None,
    };
    let mut series: Vec<&TypeSeries> = answer.by_type.series.iter().collect();
    series.sort_by_key(|series| KINDS.iter().position(|(known, _)| *known == series.kind));
    let fallback = text("an_member_fallback");
    Trends {
        figures: vec![
            Figure::new("anx_fact_sanctions", written_number(answer.total))
                .since(answer.total, compare.then_some(answer.previous_total)),
            Figure::new("anx_modt_sanctioned", written_number(recidivism.sanctioned)),
            Figure::new(
                "anx_modt_recidivism",
                recidivism
                    .rate
                    .map_or_else(|| "–".to_string(), |rate| percent(rate, 1)),
            )
            .hint(text("anx_modt_recidivism_hint"))
            .changed(again),
            Figure::new(
                "anx_modt_delay",
                answer
                    .report_delay
                    .median_sec
                    .map_or_else(|| "–".to_string(), duration),
            )
            .hint(text_with(
                "anx_modt_delay_hint",
                &[("count", &written_number(answer.report_delay.reports))],
            )),
        ],
        by_type: (!series.is_empty()).then(|| {
            stacked(
                answer
                    .by_type
                    .dates
                    .iter()
                    .map(|date| day_and_month(date))
                    .collect(),
                series
                    .iter()
                    .map(|series| Layer {
                        label: kind_label(&series.kind),
                        color: SERIES[kind_place(&series.kind)],
                        values: series.values.clone(),
                    })
                    .collect(),
                &written_number,
            )
        }),
        compare,
        moderators: answer
            .moderators
            .iter()
            .map(|moderator| {
                let parts: Vec<(&str, f64)> = KINDS
                    .iter()
                    .filter_map(|(kind, _)| {
                        let count = moderator.types.get(*kind).copied().unwrap_or_default();
                        (count > 0.0).then_some((*kind, count))
                    })
                    .collect();
                ModeratorRow {
                    member: members.show(
                        &moderator.user_id,
                        Some(moderator.name.as_deref().unwrap_or(&fallback)),
                        None,
                    ),
                    count: written_number(moderator.count),
                    share: percent(moderator.share, 0),
                    change: match relative_delta(moderator.count, moderator.previous) {
                        Some(delta) => change_in(delta, "percent", "n"),
                        None => text("anx_delta_new"),
                    },
                    mix_label: parts
                        .iter()
                        .map(|(kind, count)| {
                            format!("{} {}", kind_label(kind), written_number(*count))
                        })
                        .collect::<Vec<_>>()
                        .join(", "),
                    mix: parts
                        .iter()
                        .map(|(kind, count)| MixPart {
                            count: *count,
                            color: SERIES[kind_place(kind)],
                            title: format!("{} : {}", kind_label(kind), written_number(*count)),
                        })
                        .collect(),
                }
            })
            .collect(),
        offenders: recidivism
            .offenders
            .iter()
            .map(|offender| {
                let mut meta = text_with(
                    "anx_modt_offender_count",
                    &[("count", &written_number(offender.count))],
                );
                if let Some(day) = offender.last.as_deref().and_then(|last| last.get(..10)) {
                    meta.push_str(" · ");
                    meta.push_str(&day_and_month(day));
                }
                OffenderRow {
                    member: members.show(
                        &offender.user_id,
                        Some(offender.name.as_deref().unwrap_or(&fallback)),
                        None,
                    ),
                    meta,
                }
            })
            .collect(),
        automod,
    }
}

fn audit(legacy: &Legacy, members: &MemberFiles<'_>, zone: &Tz) -> Audit {
    let totals = legacy.totals.as_ref();
    let count = |read: fn(&Totals) -> Option<f64>| totals.and_then(read).unwrap_or_default();
    let counts = [
        ("d4_mod_warnings", "warn", count(|totals| totals.warns)),
        ("d4_mod_kicks", "kick", count(|totals| totals.kicks)),
        ("d4_mod_bans", "ban", count(|totals| totals.bans)),
        (
            "d4_mod_timeouts",
            "timeout",
            count(|totals| totals.timeouts),
        ),
    ];
    let total: f64 = counts.iter().map(|(_, _, count)| count).sum();
    let mut starts = 0.0;
    let kinds = counts
        .iter()
        .map(|(label, tone, count)| {
            let arc = if total > 0.0 {
                count / total * 100.0
            } else {
                0.0
            };
            let tile = KindTile {
                label: text(label),
                value: written_number(*count),
                tone,
                arc,
                starts,
            };
            starts += arc;
            tile
        })
        .collect();
    let trend = &legacy.daily_trend;
    Audit {
        kinds,
        total: written_number(total),
        trend: (!trend.is_empty()).then(|| {
            Plot {
                color: TREND_COLOR,
                names: trend
                    .iter()
                    .map(|day| day_then_month(&day.date_key))
                    .collect(),
                series: vec![Series {
                    label: text("d4_mod_sanctions"),
                    kind: Kind::Main,
                    values: trend
                        .iter()
                        .map(|day| Some(day.sanctions.unwrap_or_default()))
                        .collect(),
                }],
                range: None,
                has_bars: false,
                written: &written_number,
            }
            .draw()
        }),
        moderators: legacy
            .top_moderators
            .iter()
            .map(|top| {
                counted(
                    members.show(
                        &top.user_id,
                        top.moderator_tag.as_deref(),
                        top.avatar_url.as_deref(),
                    ),
                    "d4_count_actions",
                    top.count,
                )
            })
            .collect(),
        sanctioned: legacy
            .top_sanctioned_members
            .iter()
            .map(|top| {
                counted(
                    members.show(
                        &top.target_user_id,
                        top.target_tag.as_deref(),
                        top.avatar_url.as_deref(),
                    ),
                    "d4_count_sanctions",
                    top.count,
                )
            })
            .collect(),
        recent: legacy
            .recent_sanctions
            .iter()
            .map(|sanction| {
                let at = sanction.created_at.as_deref().and_then(instant);
                let target = members.show(
                    &sanction.target_user_id,
                    sanction.target_tag.as_deref(),
                    sanction.target_avatar_url.as_deref(),
                );
                let reason = sanction.reason.clone().filter(|reason| !reason.is_empty());
                Recent {
                    name: format!(
                        "{} {}",
                        target.name.to_lowercase(),
                        reason.as_deref().unwrap_or_default().to_lowercase()
                    ),
                    target,
                    tone: match sanction.kind.as_str() {
                        "BAN" | "TEMP_BAN" => "ban",
                        "KICK" => "kick",
                        "TIMEOUT" => "timeout",
                        "WARN" => "warn",
                        _ => "other",
                    },
                    kind: sanction.kind.clone(),
                    reason: reason.unwrap_or_else(|| text("d4_no_reason_specified")),
                    date: at
                        .as_ref()
                        .map(|at| date_and_time(at, zone))
                        .unwrap_or_default(),
                    moderator: members.show(
                        &sanction.moderator_user_id,
                        sanction.moderator_tag.as_deref(),
                        sanction.moderator_avatar_url.as_deref(),
                    ),
                    volume: at.map_or(0.0, |at| at.timestamp_millis() as f64),
                }
            })
            .collect(),
        first_lines: FIRST_LINES,
    }
}

fn counted(member: ShownMember, label: &str, count: f64) -> Counted {
    Counted {
        name: member.name.to_lowercase(),
        member,
        label: text_with(label, &[("count", &written_number(count))]),
        count: written_number(count),
        volume: count,
    }
}

/// `2026-12-21`, or `2026-12-21 14`, as `21/12`.
fn day_then_month(key: &str) -> String {
    match (key.get(8..10), key.get(5..7)) {
        (Some(day), Some(month)) => format!("{day}/{month}"),
        _ => key.to_string(),
    }
}
