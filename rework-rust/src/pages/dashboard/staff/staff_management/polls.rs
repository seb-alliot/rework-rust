//! What the staff is asked. Votes weigh; the results wait for the member's own,
//! not to sway it.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Asked, Staff, Tab, address,
    answer::{Poll, name_of},
    dates::{from_now, precisely},
    warnings::Filter,
};
use crate::pages::dashboard::shared::translated_texts::{
    decimal, number, percent, text, text_with,
};

const OPEN: &str = "open";
const CLOSED: &str = "closed";

/// As `components/staff/polls.html` takes it.
#[derive(Serialize)]
pub struct PollList {
    filters: Vec<Filter>,
    none: String,
    /// `None` when the bot doesn't answer.
    cards: Option<Vec<Card>>,
    /// Whether the member closes them before their end.
    closes: bool,
}

#[derive(Serialize)]
struct Card {
    id: String,
    title: String,
    description: String,
    by: String,
    is_closed: bool,
    /// Whether the member gave theirs.
    has_voted: bool,
    options: Vec<Choice>,
    voters: String,
    ends: Option<End>,
}

#[derive(Serialize)]
struct End {
    label: String,
    date: String,
}

#[derive(Serialize)]
struct Choice {
    text: String,
    /// What a vote for it sends.
    vote: String,
    is_mine: bool,
    /// Its share, once shown.
    share: Option<Share>,
}

#[derive(Serialize)]
struct Share {
    label: String,
    width: f64,
    is_top: bool,
}

pub fn open(polls: &[Poll]) -> usize {
    polls.iter().filter(|poll| !poll.is_closed()).count()
}

/// Where a new poll is shown.
pub fn open_ones(guild_id: &str) -> String {
    address(guild_id, Tab::Polls, &[("filter", OPEN)])
}

impl PollList {
    pub fn of(staff: &Staff, guild_id: &str, zone: &Tz, asked: &Asked) -> Self {
        let polls = staff.polls.as_deref();
        let all = polls.unwrap_or_default();
        let open = open(all);
        let shows_closed = match asked.filter.as_deref() {
            Some(CLOSED) => true,
            Some(OPEN) => false,
            // The results rather than an empty list.
            _ => open == 0 && !all.is_empty(),
        };
        let filter = |name, label: &str, count: usize, active| Filter {
            label: text(label),
            href: address(guild_id, Tab::Polls, &[("filter", name)]),
            count: number(count as i64),
            active,
        };
        Self {
            filters: vec![
                filter(OPEN, "sm_poll_ongoing_badge", open, !shows_closed),
                filter(CLOSED, "sx_polls_closed", all.len() - open, shows_closed),
            ],
            none: text(if shows_closed {
                "sm_empty_polls"
            } else {
                "sx_polls_none_open"
            }),
            cards: polls.map(|polls| {
                polls
                    .iter()
                    .filter(|poll| poll.is_closed() == shows_closed)
                    .map(|poll| Card::of(poll, &staff.me, zone))
                    .collect()
            }),
            closes: staff.rights.manages,
        }
    }
}

impl Card {
    fn of(poll: &Poll, me: &str, zone: &Tz) -> Self {
        let is_closed = poll.is_closed();
        let mine = poll.vote_of(me);
        let is_shown = is_closed || mine.is_some();
        let weight_of = |id: &str| -> f64 {
            let votes = poll.votes.iter().filter(|vote| vote.option_id == id);
            votes.map(|vote| vote.weight()).sum()
        };
        let total: f64 = poll.votes.iter().map(|vote| vote.weight()).sum();
        let weights = poll.options.iter().map(|option| weight_of(&option.id));
        let top = weights.fold(0.0, f64::max);
        let author = poll
            .author
            .as_ref()
            .map(|author| name_of(author.display_name.as_deref(), author.username.as_deref()));
        Self {
            id: poll.id.clone(),
            title: poll.title.clone(),
            description: poll.description.clone().unwrap_or_default(),
            by: text_with("sm_poll_by", &[("author", &author.unwrap_or_default())]),
            is_closed,
            has_voted: mine.is_some(),
            options: poll
                .options
                .iter()
                .map(|option| {
                    let weight = weight_of(&option.id);
                    let part = if total > 0.0 {
                        weight / total * 100.0
                    } else {
                        0.0
                    };
                    Choice {
                        text: option.text.clone(),
                        vote: serde_json::json!({ "pollId": poll.id, "optionId": option.id })
                            .to_string(),
                        is_mine: mine.is_some_and(|vote| vote.option_id == option.id),
                        share: is_shown.then(|| Share {
                            label: percent(part.round(), 0),
                            width: part,
                            is_top: weight > 0.0 && weight == top,
                        }),
                    }
                })
                .collect(),
            voters: text_with(
                "sx_poll_voters",
                &[
                    ("n", &number(poll.votes.len() as i64)),
                    ("weight", &decimal(total, 1)),
                ],
            ),
            ends: poll.closes_at.filter(|_| !is_closed).map(|end| End {
                label: text_with("sx_poll_ends", &[("when", &from_now(&end, zone))]),
                date: precisely(&end, zone),
            }),
        }
    }
}
