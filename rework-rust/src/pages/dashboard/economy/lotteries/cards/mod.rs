//! A lottery in the lists, with what can be done with it.
mod facts;
mod prizes;
mod questions;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    answer::{Lottery, Prize, SHORTEST, Status, Winner},
    labels::Labels,
};
use facts::{Advice, Fact, Sales};
use prizes::{PrizeChip, RequestRow, WinnerRow};
use questions::Questions;
use tools::{
    forms::form_choices::{Choice, channel_name},
    writing::translated_texts::{day_and_time, distance_to, number, text, text_with},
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
pub struct Card<'a> {
    id: &'a str,
    title: &'a str,
    description: &'a str,
    status: String,
    tone: &'static str,
    is_draft: bool,
    is_open: bool,
    is_drawn: bool,
    facts: Vec<Fact>,
    message_url: Option<&'a str>,
    advice: Vec<Advice>,
    /// Why it can't be published yet.
    blocker: Option<String>,
    may_retry: bool,
    /// Once it is published.
    sales: Option<Sales>,
    waiting: Option<String>,
    requests: Vec<RequestRow<'a>>,
    prizes: Vec<PrizeChip>,
    offers: Vec<String>,
    winners: Vec<WinnerRow<'a>>,
    questions: Questions,
}

/// A lottery that is over, as one line of the history.
#[derive(Serialize)]
pub struct Past<'a> {
    pub date: String,
    pub tickets: String,
    pub first: Option<&'a str>,
    /// Something is left to do.
    pub is_opened: bool,
    pub card: Card<'a>,
}

impl Reader<'_> {
    pub fn past<'l>(&self, lottery: &'l Lottery) -> Past<'l> {
        let date = lottery.drawn_at.or(lottery.cancelled_at);
        Past {
            date: date.map_or_else(String::new, |date| self.date(&date)),
            tickets: number(lottery.ticket_count),
            first: lottery
                .winners
                .iter()
                .find(|winner| winner.rank == 1)
                .map(Winner::name),
            is_opened: lottery.needs_attention(),
            card: self.card(lottery),
        }
    }

    pub fn card<'l>(&self, lottery: &'l Lottery) -> Card<'l> {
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
            id: &lottery.id,
            title: &lottery.title,
            description: &lottery.description,
            status: text(status),
            tone,
            is_draft,
            is_open: lottery.status == Status::Open,
            is_drawn: lottery.status == Status::Drawn,
            facts: self.facts(lottery, now),
            // Only an address of the web goes in a link.
            message_url: lottery
                .message_url
                .as_deref()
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
}
