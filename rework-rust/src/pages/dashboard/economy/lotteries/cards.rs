//! A lottery in the lists, with what can be done with it.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    answer::{Lottery, Prize, Request, SHORTEST, Status, Winner},
    labels::Labels,
};
use crate::pages::dashboard::shared::{
    form_choices::{Choice, channel_name},
    translated_texts::{day_and_time, distance_to, number, text, text_with},
};

/// What the cards are made from.
pub struct Reader<'a> {
    pub labels: Labels<'a>,
    pub channels: &'a [Choice],
    pub economy_is_on: bool,
    pub rpg_is_on: bool,
    pub zone: Tz,
}

/// As `components/lotteries/card.html` takes it.
#[derive(Serialize)]
pub struct Card {
    id: String,
    title: String,
    description: String,
    status: String,
    tone: &'static str,
    is_draft: bool,
    is_open: bool,
    is_drawn: bool,
    facts: Vec<Fact>,
    message_url: Option<String>,
    advice: Vec<Advice>,
    /// Why it can't be published yet.
    blocker: Option<String>,
    may_retry: bool,
    /// Once it is published.
    sales: Option<Sales>,
    waiting: Option<String>,
    requests: Vec<RequestRow>,
    prizes: Vec<PrizeChip>,
    offers: Vec<String>,
    winners: Vec<WinnerRow>,
    questions: Questions,
}

#[derive(Serialize)]
struct Fact {
    icon: &'static str,
    text: String,
}

#[derive(Serialize)]
struct Advice {
    level: &'static str,
    title: String,
    text: String,
}

#[derive(Serialize)]
struct Sales {
    tickets: String,
    participants: String,
    prizes: String,
    filled: Option<Filled>,
}

/// How much of its most tickets is sold.
#[derive(Serialize)]
struct Filled {
    percent: i64,
    text: String,
}

#[derive(Serialize)]
struct RequestRow {
    id: String,
    name: String,
    avatar_url: Option<String>,
    offer: String,
    date: String,
}

#[derive(Serialize)]
struct PrizeChip {
    label: String,
    is_given_by_staff: bool,
}

#[derive(Serialize)]
struct WinnerRow {
    id: String,
    rank: i64,
    name: String,
    avatar_url: Option<String>,
    prize: String,
    state: String,
    is_given: bool,
    is_given_by_staff: bool,
    reroll_question: String,
}

/// Asked before each action that can't be undone.
#[derive(Serialize)]
struct Questions {
    publish: String,
    draw: String,
    cancel: String,
    delete: String,
}

/// A lottery that is over, as one line of the history.
#[derive(Serialize)]
pub struct Past {
    pub date: String,
    pub tickets: String,
    pub first: Option<String>,
    /// Something is left to do.
    pub is_opened: bool,
    pub card: Card,
}

impl Reader<'_> {
    pub fn past(&self, lottery: &Lottery) -> Past {
        let date = lottery.drawn_at.or(lottery.cancelled_at);
        Past {
            date: date.map_or_else(String::new, |date| self.date(&date)),
            tickets: number(lottery.ticket_count),
            first: lottery
                .winners
                .iter()
                .find(|winner| winner.rank == 1)
                .map(|winner| winner.name().to_owned()),
            is_opened: lottery.needs_attention(),
            card: self.card(lottery),
        }
    }

    pub fn card(&self, lottery: &Lottery) -> Card {
        let now = Utc::now();
        let (status, tone) = match lottery.status {
            Status::Draft => ("lot_status_draft", "neutral"),
            Status::Open => ("lot_status_open", "success"),
            Status::Drawn => ("lot_status_drawn", "primary"),
            Status::Cancelled => ("lot_status_cancelled", "danger"),
        };
        let is_draft = lottery.status == Status::Draft;
        let blocker = lottery.publish_blocker(now).filter(|_| is_draft);
        let blocker =
            blocker.map(|name| text_with(name, &[("min", &SHORTEST.num_minutes().to_string())]));
        let waiting = lottery.requests.len();
        Card {
            id: lottery.id.clone(),
            title: lottery.title.clone(),
            description: lottery.description.clone(),
            status: text(status),
            tone,
            is_draft,
            is_open: lottery.status == Status::Open,
            is_drawn: lottery.status == Status::Drawn,
            facts: self.facts(lottery, now),
            // Only an address of the web goes in a link.
            message_url: lottery
                .message_url
                .clone()
                .filter(|url| url.starts_with("https://")),
            advice: self.advice(lottery, blocker.as_deref()),
            blocker,
            may_retry: lottery.status == Status::Drawn && lottery.failed_prizes() > 0,
            sales: (!is_draft).then(|| Sales::of(lottery)),
            waiting: (waiting > 0)
                .then(|| text_with("lot_requests_heading", &[("count", &waiting.to_string())])),
            requests: lottery
                .requests
                .iter()
                .map(|request| self.request(request))
                .collect(),
            prizes: lottery
                .prizes
                .iter()
                .map(|prize| PrizeChip {
                    label: self.labels.prize(prize),
                    is_given_by_staff: matches!(prize, Prize::Custom { .. }),
                })
                .collect(),
            offers: lottery
                .offers
                .iter()
                .map(|offer| self.labels.offer(offer))
                .collect(),
            winners: lottery
                .winners
                .iter()
                .map(|winner| self.winner(winner))
                .collect(),
            questions: self.questions(lottery),
        }
    }

    fn date(&self, date: &DateTime<Utc>) -> String {
        day_and_time(date, &self.zone)
    }

    /// The channel of the lottery, for after a `#`.
    fn channel_after_mark(&self, lottery: &Lottery) -> String {
        let Some(id) = &lottery.channel_id else {
            return text("lot_none");
        };
        let name = channel_name(id, self.channels);
        name.trim_start_matches('#').to_owned()
    }

    fn drawn(&self, lottery: &Lottery, now: DateTime<Utc>) -> String {
        let dated = |name, date: &DateTime<Utc>| text_with(name, &[("date", &self.date(date))]);
        match (lottery.status, lottery.drawn_at, lottery.cancelled_at) {
            (Status::Drawn, Some(date), _) => dated("lot_drawn_on", &date),
            (Status::Cancelled, _, Some(date)) => dated("lot_cancelled_on", &date),
            (Status::Open, ..) if lottery.ends_at <= now => text("lot_draw_due"),
            (Status::Open, ..) => {
                let left = distance_to(&lottery.ends_at);
                text_with(
                    "lot_draw_on_countdown",
                    &[
                        ("date", &self.date(&lottery.ends_at)),
                        ("when", &text_with("date_in", &[("age", &left)])),
                    ],
                )
            }
            _ => dated("lot_draw_on", &lottery.ends_at),
        }
    }

    fn facts(&self, lottery: &Lottery, now: DateTime<Utc>) -> Vec<Fact> {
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

    fn advice(&self, lottery: &Lottery, blocker: Option<&str>) -> Vec<Advice> {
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

    fn request(&self, request: &Request) -> RequestRow {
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

    fn winner(&self, winner: &Winner) -> WinnerRow {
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

    fn questions(&self, lottery: &Lottery) -> Questions {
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

impl Sales {
    fn of(lottery: &Lottery) -> Self {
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
