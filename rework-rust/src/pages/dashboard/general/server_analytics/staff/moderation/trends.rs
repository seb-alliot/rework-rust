//! The trend of the sanctions, and the share of each moderator.
use runique::prelude::*;

use super::{
    KINDS,
    bot_answers::{TrendsAnswer, TypeSeries},
    kind_label,
};
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use page_discord_logs::automod_triggers::AutomodTriggers;
use server_analytics_frame::drawing::chart_card::{
    SERIES, day_and_month, relative_delta, written_number,
};
use tools::{
    figures::{
        charts::{Chart, Layer, stacked},
        measures::{Change, Figure},
    },
    writing::translated_texts::{change_in, duration, percent, text, text_with},
};

pub(super) const TREND_COLOR: &str = "#f43f5e";

#[derive(Serialize)]
pub(super) struct Trends {
    figures: Vec<Figure>,
    by_type: Option<Chart>,
    pub(super) compare: bool,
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

/// The place of a kind among the known ones; the first for another.
fn kind_place(kind: &str) -> usize {
    KINDS
        .iter()
        .position(|(known, _)| *known == kind)
        .unwrap_or_default()
}

pub(super) fn trends_shown(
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
