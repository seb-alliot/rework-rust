//! What is asked before a deed on a lottery.
use runique::prelude::*;

use super::Reader;
use crate::answer::Lottery;
use pages_core::dashboard::shared::writing::translated_texts::{number, text, text_with};

/// Asked before each action that can't be undone.
#[derive(Serialize)]
pub(super) struct Questions {
    publish: String,
    draw: String,
    cancel: String,
    delete: String,
}

impl Reader<'_> {
    pub(super) fn questions(&self, lottery: &Lottery) -> Questions {
        let title = |name| text_with(name, &[("title", &lottery.title)]);
        let tickets = number(lottery.ticket_count);
        let channel = self.channel_after_mark(lottery);
        Questions {
            publish: [
                title("lot_publish_confirm_title"),
                String::new(),
                text_with("lot_publish_confirm_desc", &[("channel", &channel)]),
                format!("• {}", text("lot_publish_impact_locked")),
                format!(
                    "• {}",
                    text_with(
                        "lot_publish_impact_draw",
                        &[("date", &self.date(&lottery.ends_at))]
                    )
                ),
            ]
            .join("\n"),
            draw: format!(
                "{}\n\n{}",
                title("lot_draw_confirm_title"),
                text_with(
                    "lot_draw_confirm_desc",
                    &[
                        ("tickets", &tickets),
                        ("participants", &number(lottery.participants))
                    ]
                ),
            ),
            cancel: [
                title("lot_cancel_confirm_title"),
                String::new(),
                text("lot_cancel_confirm_desc"),
                format!(
                    "• {}",
                    text_with("lot_cancel_impact_refund", &[("tickets", &tickets)])
                ),
                format!("• {}", text("lot_cancel_impact_final")),
            ]
            .join("\n"),
            delete: format!(
                "{}\n\n{}",
                title("lot_delete_confirm_title"),
                text("lot_delete_confirm_desc"),
            ),
        }
    }
}
