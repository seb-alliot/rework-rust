//! The tab of the chart.
use runique::prelude::*;

use super::{Asked, Tab, address, staff::Staff};
use crate::staff_management::{
    chart_views::{
        canvas::{Board, CanvasAnswer},
        chart::{Chart, Schema},
    },
    grades_and_poles::organisation::Organisation,
};
use guild_staff::organisation::{organisation_chart, organisation_schema};
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer, page::filter_links::FilterLink, page::member_visit::Visit,
    writing::translated_texts::text,
};

/// The chart, or its free canvas.
#[derive(Serialize)]
pub(super) struct ChartTab {
    modes: Vec<FilterLink>,
    pub(super) chart: Option<Chart>,
    board: Option<Board>,
    /// The bot didn't answer.
    is_missing: bool,
}

impl ChartTab {
    pub(super) async fn load(visit: &Visit, staff: &Staff, asked: &Asked) -> Self {
        let id = visit.guild_id();
        let is_canvas = asked.mode.as_deref() == Some("canvas");
        let modes = [
            ("chart", "sm_org_mode_chart"),
            ("canvas", "sm_org_mode_canvas"),
        ]
        .into_iter()
        .map(|(mode, label)| FilterLink {
            label: text(label),
            href: address(
                id,
                Tab::Chart,
                &[("mode", if mode == "chart" { "" } else { mode })],
            ),
            active: is_canvas == (mode == "canvas"),
        })
        .collect();
        let schema = read_answer::<Schema>(organisation_schema::read(
            visit.engine(),
            visit.member.clone(),
        ));
        let (chart, board) = if is_canvas {
            let (schema, saved) = tokio::join!(
                schema,
                read_answer::<CanvasAnswer>(organisation_chart::read(
                    visit.engine(),
                    visit.member.clone()
                ))
            );
            (
                None,
                schema.map(|schema| Board::of(staff, &schema, saved, id)),
            )
        } else {
            let (schema, organisation) = tokio::join!(schema, Organisation::ask(visit));
            (
                schema.map(|schema| Chart::of(staff, &schema, id, organisation.order())),
                None,
            )
        };
        Self {
            modes,
            is_missing: chart.is_none() && board.is_none(),
            chart,
            board,
        }
    }
}
