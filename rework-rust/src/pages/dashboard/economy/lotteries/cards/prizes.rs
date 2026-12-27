//! The prizes, who won them and who asked for one.
use runique::prelude::*;

use super::Reader;
use crate::answer::{Request, Winner};
use tools::writing::translated_texts::{text, text_with};

#[derive(Serialize)]
pub(super) struct RequestRow<'a> {
    id: &'a str,
    name: &'a str,
    avatar_url: Option<&'a str>,
    offer: String,
    date: String,
}

#[derive(Serialize)]
pub(super) struct PrizeChip {
    pub(super) label: String,
    pub(super) is_given_by_staff: bool,
}

#[derive(Serialize)]
pub(super) struct WinnerRow<'a> {
    id: &'a str,
    rank: i64,
    name: &'a str,
    avatar_url: Option<&'a str>,
    prize: String,
    state: String,
    is_given: bool,
    is_given_by_staff: bool,
    reroll_question: String,
}

impl Reader<'_> {
    pub(super) fn request<'l>(&self, request: &'l Request) -> RequestRow<'l> {
        RequestRow {
            id: &request.id,
            name: request.name(),
            avatar_url: request.avatar_url.as_deref(),
            offer: request.offer.as_ref().map_or_else(
                || text("lot_prize_unreadable"),
                |offer| self.labels.offer(offer),
            ),
            date: self.date(&request.created_at),
        }
    }

    pub(super) fn winner<'l>(&self, winner: &'l Winner) -> WinnerRow<'l> {
        let is_given = winner.paid_at.is_some();
        let is_given_by_staff = winner.is_given_by_staff();
        WinnerRow {
            id: &winner.id,
            rank: winner.rank,
            name: winner.name(),
            avatar_url: winner.avatar_url.as_deref(),
            prize: winner.prize.as_ref().map_or_else(
                || text("lot_prize_unreadable"),
                |prize| self.labels.prize(prize),
            ),
            state: text(match winner.failure.as_deref() {
                _ if is_given => "lot_prize_given",
                _ if is_given_by_staff => "lot_prize_to_deliver",
                None => "lot_prize_pending",
                Some("member_left") => "lot_failure_member_left",
                Some("role_blocked") => "lot_failure_role_blocked",
                Some("item_gone") => "lot_failure_item_gone",
                Some(_) => "lot_failure_error",
            }),
            is_given,
            is_given_by_staff,
            reroll_question: format!(
                "{}\n\n{}",
                text_with(
                    "lot_reroll_confirm_title",
                    &[("rank", &winner.rank.to_string())]
                ),
                text_with("lot_reroll_confirm_desc", &[("name", winner.name())]),
            ),
        }
    }
}
