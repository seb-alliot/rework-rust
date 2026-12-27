//! The tabs of the page and the panel on the side.
use runique::prelude::*;

use super::{Tab, place_of};
use crate::answer::{Answer, Lottery, Status};
use tools::{
    figures::measures::PageTab,
    writing::translated_texts::{number, text, text_with},
};

/// A line of the panel on the side.
#[derive(Serialize)]
pub(super) struct Fact {
    pub(super) label: String,
    pub(super) value: String,
    /// The first lottery where something waits.
    pub(super) waits: Option<Link>,
}

#[derive(Serialize)]
pub(super) struct Link {
    label: String,
    href: String,
}

pub(super) fn tabs(answer: &Answer, open: Tab, address: &str, may_manage: bool) -> Vec<PageTab> {
    let over = answer
        .lotteries
        .iter()
        .filter(|lottery| lottery.is_over())
        .count();
    let counted = |name, count: usize| match count {
        0 => text(name),
        count => format!("{} ({count})", text(name)),
    };
    let mut tabs = vec![
        PageTab {
            label: counted("lot_tab_current", answer.lotteries.len() - over),
            icon: "ticket",
            href: address.to_owned(),
            active: open == Tab::Current,
        },
        PageTab {
            label: counted("lot_tab_history", over),
            icon: "clock",
            href: Tab::History.address(address),
            active: open == Tab::History,
        },
    ];
    if may_manage {
        tabs.push(PageTab {
            label: text("lot_tab_overview"),
            icon: "bar-chart-3",
            href: Tab::Overview.address(address),
            active: open == Tab::Overview,
        });
    }
    tabs
}

pub(super) fn facts(answer: &Answer, address: &str) -> [Fact; 5] {
    let with = |status| {
        answer
            .lotteries
            .iter()
            .filter(move |lottery| lottery.status == status)
    };
    let fact = |name: &str, value: String| Fact {
        label: text(name),
        value,
        waits: None,
    };
    let waiting = |name: &str, jump: &str, count: fn(&Lottery) -> usize| {
        let total: usize = answer.lotteries.iter().map(count).sum();
        let first = answer.lotteries.iter().find(|lottery| count(lottery) > 0);
        let total = total.to_string();
        Fact {
            waits: first.map(|lottery| Link {
                label: text_with(jump, &[("count", &total)]),
                href: place_of(lottery, address),
            }),
            ..fact(name, total)
        }
    };
    [
        fact(
            "lot_status_panel_open",
            with(Status::Open).count().to_string(),
        ),
        fact(
            "lot_status_panel_drafts",
            with(Status::Draft).count().to_string(),
        ),
        fact(
            "lot_status_panel_tickets",
            number(with(Status::Open).map(|lottery| lottery.ticket_count).sum()),
        ),
        waiting(
            "lot_status_panel_requests",
            "lot_status_panel_requests_jump",
            |lottery| lottery.requests.len(),
        ),
        waiting(
            "lot_status_panel_awaiting",
            "lot_status_panel_awaiting_jump",
            Lottery::prizes_to_give,
        ),
    ]
}
