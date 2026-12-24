//! The rankings: the last season, all of them, one against another.
use runique::prelude::*;

use super::{MEASURES, Reader, current_season::BAR_COLOR, page_content::Head, standings};
use crate::{
    answer::{Season, Stats, Status},
    prizes::Prizes,
    standings::{Leaderboards, Standing},
};
use pages_core::dashboard::shared::{
    figures::{
        charts::{Chart, Kind, Plot, Series},
        measures::MetricTab,
    },
    writing::translated_texts::{number, text, text_with},
};

/// The final ranking of an ended season.
#[derive(Serialize)]
pub(super) struct Board {
    title: String,
    period: String,
    close: String,
    /// `None` when the bot doesn't answer.
    standings: Option<Vec<Standing>>,
    ranked: Vec<Standing>,
}

/// What the last season gave, while none is under way.
#[derive(Serialize)]
pub(super) struct Recap {
    pub(super) head: Head,
    pub(super) board: String,
    /// `None` when the bot doesn't answer.
    pub(super) podium: Option<Vec<Standing>>,
    pub(super) prizes: Prizes,
}

#[derive(Serialize)]
pub(super) struct All {
    /// With two ended seasons at least.
    comparison: Option<Comparison>,
    pub(super) seasons: Vec<Row>,
    /// A single season runs at a time.
    may_start: bool,
}

#[derive(Serialize)]
struct Comparison {
    metrics: Vec<MetricTab>,
    chart: Chart,
}

#[derive(Serialize)]
pub(super) struct Row {
    head: Head,
    is_active: bool,
    is_upcoming: bool,
    pub(super) participants: Option<String>,
    prizes: Prizes,
    pub(super) board: String,
    start_question: String,
    delete_question: String,
}

impl Reader<'_> {
    pub(super) fn board(&self, season: &Season, ranking: Option<Leaderboards>) -> Board {
        let ranked = ranking
            .as_ref()
            .map(|ranking| &ranking.ranked_standings[..]);
        Board {
            title: text_with("sea_board_title", &[("name", &season.name)]),
            period: season.period(&self.zone),
            close: self.all_address(),
            ranked: standings::by_points(ranked.unwrap_or_default(), self.guild_id),
            standings: ranking
                .map(|ranking| standings::by_xp(ranking.leaderboard.iter(), self.guild_id)),
        }
    }

    pub(super) fn all(&self, metric: Option<&str>) -> All {
        All {
            comparison: self.comparison(metric),
            may_start: self.answer.active_season.is_none(),
            seasons: self
                .answer
                .seasons
                .iter()
                .map(|season| Row {
                    head: Head::of(season, season.name.clone(), season.period(&self.zone)),
                    is_active: season.status == Status::Active,
                    is_upcoming: season.status == Status::Upcoming,
                    participants: (season.status == Status::Ended).then(|| {
                        let count = season.count.as_ref().map_or(0, |count| count.snapshots);
                        text_with("sea_participants_count", &[("count", &number(count))])
                    }),
                    prizes: Prizes::of(season, self.roles),
                    board: self.board_address(season),
                    start_question: season.start_question(),
                    delete_question: season.delete_question(),
                })
                .collect(),
        }
    }

    /// The ended seasons side by side, the oldest first: one measure at a time,
    /// their scales have nothing in common.
    fn comparison(&self, metric: Option<&str>) -> Option<Comparison> {
        let mut ended: Vec<_> = self
            .answer
            .seasons
            .iter()
            .filter(|season| season.status == Status::Ended)
            .filter_map(|season| Some((season.number, season.stats.as_ref()?)))
            .collect();
        ended.sort_by_key(|(number, _)| *number);
        let (_, last) = ended.last().filter(|_| ended.len() > 1)?;
        let shown = MEASURES
            .iter()
            .find(|(id, ..)| Some(*id) == metric)
            .unwrap_or(&MEASURES[0]);
        let values = |of: fn(&Stats) -> i64| -> Vec<f64> {
            ended.iter().map(|(_, stats)| of(stats) as f64).collect()
        };
        Some(Comparison {
            metrics: MEASURES
                .iter()
                .map(|(id, label, of)| MetricTab {
                    href: format!("{}&metric={id}", self.all_address()),
                    active: *id == shown.0,
                    ..MetricTab::new(text(label), number(of(last)), &values(*of), BAR_COLOR)
                })
                .collect(),
            chart: Plot {
                color: BAR_COLOR,
                names: ended
                    .iter()
                    .map(|(number, _)| {
                        text_with("sea_stats_season_label", &[("number", &number.to_string())])
                    })
                    .collect(),
                series: vec![Series {
                    label: text(shown.1),
                    kind: Kind::Main,
                    values: values(shown.2).into_iter().map(Some).collect(),
                }],
                range: None,
                has_bars: true,
                written: &|value| number(value.round() as i64),
            }
            .draw(),
        })
    }
}
