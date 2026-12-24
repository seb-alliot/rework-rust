//! What a lottery says of itself: its figures, its sales, its advice.
use runique::prelude::*;

use super::Reader;
use crate::answer::{Lottery, Prize, Status};
use pages_core::dashboard::shared::{
    forms::form_choices::channel_name,
    writing::translated_texts::{number, text, text_with},
};

#[derive(Serialize)]
pub(super) struct Fact {
    icon: &'static str,
    text: String,
}

#[derive(Serialize)]
pub(super) struct Advice {
    level: &'static str,
    pub(super) title: String,
    text: String,
}

#[derive(Serialize)]
pub(super) struct Sales {
    tickets: String,
    pub(super) participants: String,
    pub(super) prizes: String,
    filled: Option<Filled>,
}

/// How much of its most tickets is sold.
#[derive(Serialize)]
struct Filled {
    percent: i64,
    text: String,
}

impl Reader<'_> {
    pub(super) fn facts(&self, lottery: &Lottery, now: DateTime<Utc>) -> Vec<Fact> {
        let counted = |name, count: i64| text_with(name, &[("count", &number(count))]);
        let fact = |icon, text| Fact { icon, text };
        let mut facts = vec![
            fact("calendar", self.drawn(lottery, now)),
            fact("hash", self.channel_after_mark(lottery)),
            fact(
                "user",
                match lottery.max_tickets_per_member {
                    0 => text("lot_limit_unlimited"),
                    most => counted("lot_limit_value", most),
                },
            ),
        ];
        if let Some(most) = lottery.max_tickets {
            facts.push(fact("ticket", counted("lot_max_total_value", most)));
        }
        if let Some(interested) = lottery.interested {
            let text = counted("discord_events_interested", interested);
            facts.push(fact("bell", text));
        }
        if let Some(id) = lottery.request_channel_id.as_deref() {
            let channel = channel_name(id, self.channels);
            let text = text_with("lot_requests_in", &[("channel", &channel)]);
            facts.push(fact("inbox", text));
        }
        if !lottery.required_role_ids.is_empty() {
            let roles: Vec<_> = lottery
                .required_role_ids
                .iter()
                .map(|id| format!("@{}", self.labels.roles.name(id)))
                .collect();
            let text = text_with("lot_reserved_to", &[("roles", &roles.join(", "))]);
            facts.push(fact("users", text));
        }
        facts
    }

    pub(super) fn advice(&self, lottery: &Lottery, blocker: Option<&str>) -> Vec<Advice> {
        let warning = |title, text| Advice {
            level: "warning",
            title,
            text,
        };
        let counted = |name, count: i64| text_with(name, &[("count", &count.to_string())]);
        let mut advice = Vec::new();
        if let Some(blocker) = blocker {
            advice.push(Advice {
                level: "info",
                title: text("lot_draft_not_ready"),
                text: blocker.to_owned(),
            });
        }
        if !lottery.is_over() {
            let blocked = self.blocked_roles(lottery);
            if !blocked.is_empty() {
                advice.push(warning(
                    text("lot_advice_blocked_title"),
                    format!(
                        "{}\n{}",
                        text("lot_advice_blocked_desc"),
                        blocked.join("\n")
                    ),
                ));
            }
            if !self.economy_is_on && lottery.uses_economy() {
                advice.push(warning(
                    text("lot_advice_economy_off_title"),
                    text("lot_advice_economy_off_desc"),
                ));
            } else if !self.rpg_is_on && lottery.uses_items() {
                advice.push(warning(
                    text("lot_advice_rpg_off_title"),
                    text("lot_advice_rpg_off_desc"),
                ));
            }
        }
        let failed = lottery.failed_prizes() as i64;
        if lottery.status == Status::Drawn && failed > 0 {
            advice.push(warning(
                counted("lot_advice_failed_title", failed),
                text("lot_advice_failed_desc"),
            ));
        }
        if lottery.status == Status::Cancelled && lottery.unrefunded_purchases > 0 {
            advice.push(warning(
                counted("lot_advice_unrefunded_title", lottery.unrefunded_purchases),
                text("lot_advice_unrefunded_desc"),
            ));
        }
        advice
    }

    /// `• @Champion: …`, for each role the bot won't be able to give.
    fn blocked_roles(&self, lottery: &Lottery) -> Vec<String> {
        lottery
            .prizes
            .iter()
            .filter_map(|prize| {
                let Prize::Role { role_id } = prize else {
                    return None;
                };
                let reason = self.labels.roles.refusal(role_id)?.reason();
                let role = self.labels.prize(prize);
                let line = text_with(
                    "lot_blocked_role_line",
                    &[("role", &role), ("reason", &reason)],
                );
                Some(format!("• {line}"))
            })
            .collect()
    }
}

impl Sales {
    pub(super) fn of(lottery: &Lottery) -> Self {
        let tickets = number(lottery.ticket_count);
        Self {
            tickets: match lottery.max_tickets {
                Some(most) => text_with(
                    "lot_pool_of_max",
                    &[("count", &tickets), ("max", &number(most))],
                ),
                None => tickets,
            },
            participants: number(lottery.participants),
            prizes: lottery.prizes.len().to_string(),
            filled: lottery.sold_percent().map(|percent| Filled {
                percent,
                text: if percent >= 100 && lottery.status == Status::Open {
                    text("lot_fill_full")
                } else {
                    text_with("lot_fill_value", &[("percent", &percent.to_string())])
                },
            }),
        }
    }
}
