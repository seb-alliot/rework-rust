//! The board of the tournament, its draw and its next reading.
use chrono::TimeDelta;
use runique::prelude::*;

use super::Known;
use crate::{
    Tab,
    answer::{Board, Draw, Status, Tournament},
    labels::{phase_name, text_of},
    phase_board::{BoardPicture, Label, Painter},
};
use pages_core::dashboard::shared::{figures::measures::PageTab, writing::translated_texts::text};

/// A draw is read again at each name, within these limits: the bot counts the
/// readings of an address.
const SOONEST_READING: TimeDelta = TimeDelta::seconds(2);

const LATEST_READING: TimeDelta = TimeDelta::seconds(25);

/// The bot may keep an answer for a second.
const READING_MARGIN: TimeDelta = TimeDelta::milliseconds(500);

/// As `components/tournaments/board_tab.html` takes it.
#[derive(Serialize)]
pub struct BoardTab {
    pub(super) draw: Option<DrawPicture>,
    /// It may still change.
    is_preview: bool,
    /// When there are several.
    pub(super) phases: Vec<PageTab>,
    /// Where the matches are picked by hand.
    layout_href: Option<String>,
    /// Its players are not known yet.
    waits: bool,
    /// Not enough entrants.
    is_empty: bool,
    pub(super) board: Option<BoardPicture>,
    hint: Option<String>,
}

#[derive(Serialize)]
pub(super) struct DrawPicture {
    /// The last one drawn.
    last: Option<Label>,
    waiting: String,
    revealed: i64,
    total: i64,
    progress: String,
    /// Those before it.
    drawn: Vec<Label>,
}

impl Known<'_> {
    pub(super) fn board(
        &self,
        phase: usize,
        layout_href: Option<String>,
        painter: &Painter,
    ) -> BoardTab {
        let detail = self.detail;
        let tournament = self.tournament();
        let views = &detail.board.phases;
        let is_empty = detail.entrants.len() < 2;
        let view = views.get(phase);
        let is_played = tournament.status == Status::Running && detail.draw.is_none();
        BoardTab {
            draw: detail
                .draw
                .as_ref()
                .map(|draw| DrawPicture::of(draw, &detail.board, painter)),
            is_preview: !tournament.status.has_started(),
            phases: phase_tabs(&detail.board, phase, |index| {
                format!("{}&phase={index}", self.tab_address(Tab::Board))
            }),
            layout_href,
            waits: detail.draw.is_none() && view.is_some_and(|view| !view.known),
            is_empty,
            board: view.filter(|_| !is_empty).map(|view| painter.draw(view)),
            hint: (is_played && self.may_manage).then(|| {
                text(if tournament.vote_minutes > 0 {
                    "trn_votes_board_hint"
                } else {
                    "trn_board_hint"
                })
            }),
        }
    }
}

/// The matches are picked by hand: nothing to draw.
pub fn has_no_draw(tournament: &Tournament) -> bool {
    let mut phases = tournament.phases.iter();
    phases.any(|phase| phase.source.phase.is_none() && phase.layout.is_some())
}

/// None for a single phase. `href`: where each one is shown.
fn phase_tabs(board: &Board, opened: usize, href: impl Fn(usize) -> String) -> Vec<PageTab> {
    if board.phases.len() < 2 {
        return Vec::new();
    }
    board
        .phases
        .iter()
        .enumerate()
        .map(|(index, view)| PageTab {
            label: phase_name(&view.name, index),
            icon: if view.complete { "check" } else { "git-branch" },
            href: href(index),
            active: index == opened,
        })
        .collect()
}

impl BoardTab {
    /// For who only follows a tournament that has started. `hint`: what is said
    /// under the board.
    pub fn to_follow(
        board: &Board,
        draw: Option<&Draw>,
        phase: usize,
        painter: &Painter,
        hint: Option<String>,
    ) -> Self {
        let view = board.phases.get(phase);
        Self {
            draw: draw.map(|draw| DrawPicture::of(draw, board, painter)),
            is_preview: false,
            phases: phase_tabs(board, phase, |index| format!("?phase={index}")),
            layout_href: None,
            waits: draw.is_none() && view.is_some_and(|view| !view.known),
            is_empty: false,
            board: view.map(|view| painter.draw(view)),
            hint,
        }
    }
}

impl DrawPicture {
    pub(super) fn of(draw: &Draw, board: &Board, painter: &Painter) -> Self {
        let mut drawn: Vec<_> = board
            .standings
            .iter()
            .map(|standing| &standing.entrant)
            .filter(|entrant| !entrant.placeholder)
            .collect();
        drawn.sort_by_key(|entrant| std::cmp::Reverse(entrant.seed));
        let mut drawn = drawn
            .into_iter()
            .map(|entrant| painter.label(Some(entrant), ""));
        Self {
            last: drawn.next(),
            waiting: text("trn_draw_soon"),
            revealed: draw.revealed,
            total: draw.total,
            progress: text_of(
                "trn_draw_progress",
                &[("count", draw.revealed), ("total", draw.total)],
            ),
            drawn: drawn.collect(),
        }
    }
}

/// When the next name is out, in milliseconds.
pub fn next_reading(draw: &Draw) -> i64 {
    let next = draw.starts_at
        + TimeDelta::milliseconds((draw.revealed + 1).saturating_mul(draw.step_ms))
        + READING_MARGIN;
    (next - Utc::now())
        .clamp(SOONEST_READING, LATEST_READING)
        .num_milliseconds()
}
