//! The prizes, who won them and who asked for one.
use runique::prelude::*;

use super::Reader;
use crate::answer::{Request, Winner};
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

#[derive(Serialize)]
pub(super) struct RequestRow {
    pub(super) id: String,
    name: String,
    avatar_url: Option<String>,
    offer: String,
    date: String,
}

#[derive(Serialize)]
pub(super) struct PrizeChip {
    pub(super) label: String,
    pub(super) is_given_by_staff: bool,
}

#[derive(Serialize)]
pub(super) struct WinnerRow {
    pub(super) id: String,
    pub(super) rank: i64,
    name: String,
    avatar_url: Option<String>,
    prize: String,
    state: String,
    is_given: bool,
    is_given_by_staff: bool,
    reroll_question: String,
}

impl Reader<'_> {
    pub(super) fn request(&self, request: &Request) -> RequestRow {
        RequestRow {
            id: request.id.clone(),
            name: request.name().to_owned(),
            avatar_url: request.avatar_url.clone(),
            offer: request.offer.as_ref().map_or_else(
                || text("lot_prize_unreadable"),
                |offer| self.labels.offer(offer),
            ),
            date: self.date(&request.created_at),
        }
    }

    pub(super) fn winner(&self, winner: &Winner) -> WinnerRow {
        let is_given = winner.paid_at.is_some();
        let is_given_by_staff = winner.is_given_by_staff();
        WinnerRow {
            id: winner.id.clone(),
            rank: winner.rank,
            name: winner.name().to_owned(),
            avatar_url: winner.avatar_url.clone(),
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
