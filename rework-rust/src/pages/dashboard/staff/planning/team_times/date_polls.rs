//! The polls that look for a date, as `components/planning/date_polls.html` shows them.
use std::borrow::Cow;

use runique::{
    chrono::{SecondsFormat, TimeDelta},
    prelude::*,
};

use super::picks;
use crate::{
    address::Address,
    answer::{Named, Person, Staff},
    clock::{Clock, short_day, short_weekday},
};
use dashboard_frame::visit::member_visit::Visit;
use guild_staff::agenda::date_polls;
use tools::{
    answers::route_answers::read_answer,
    writing::translated_texts::{text, text_with},
};

pub const PATH: &str = "/date-polls";
const OPEN: &str = "OPEN";
const MEETING: &str = "MEETING";

/// `/date-polls`
#[derive(Default, Deserialize)]
pub struct Polls {
    pub polls: Vec<Poll>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Poll {
    pub id: String,
    title: String,
    kind: String,
    duration_min: i32,
    slots: Vec<DateTime<Utc>>,
    creator_id: String,
    status: String,
    chosen_slot: Option<DateTime<Utc>>,
    votes: Vec<Vote>,
    scores: Vec<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Vote {
    user_id: String,
    yes: Vec<DateTime<Utc>>,
    maybe: Vec<DateTime<Utc>>,
}

/// What the component calls `polls`.
#[derive(Serialize)]
pub struct ShownPolls<'a> {
    address: String,
    list: Vec<ShownPoll>,
    people: Vec<Named<'a>>,
    tomorrow: String,
}

#[derive(Serialize)]
struct ShownPoll {
    address: String,
    title: String,
    about: String,
    is_open: bool,
    may_manage: bool,
    slots: Vec<ShownSlot>,
}

#[derive(Serialize)]
struct ShownSlot {
    value: String,
    when: String,
    counts: String,
    voters: String,
    is_best: bool,
    answer: &'static str,
    /// What a click turns the answer into.
    next: &'static str,
    is_chosen: bool,
}

impl Polls {
    pub async fn read(visit: &Visit) -> Self {
        let polls = date_polls::read(visit.engine(), visit.member.clone());
        read_answer(polls).await.unwrap_or_default()
    }
}

impl Poll {
    fn vote_of(&self, user_id: &str) -> Option<&Vote> {
        self.votes.iter().find(|vote| vote.user_id == user_id)
    }

    /// The answers of `user_id` once the one about `slot` is `answer`: `yes` and `maybe`.
    pub fn answers_with(
        &self,
        user_id: &str,
        slot: DateTime<Utc>,
        answer: &str,
    ) -> [Vec<String>; 2] {
        let vote = self.vote_of(user_id);
        [
            ("yes", vote.map(|vote| &vote.yes)),
            ("maybe", vote.map(|vote| &vote.maybe)),
        ]
        .map(|(name, given)| {
            let others = given.into_iter().flatten().filter(|at| **at != slot);
            others
                .chain((name == answer).then_some(&slot))
                .map(written)
                .collect()
        })
    }
}

fn written(at: &DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub async fn shown<'a>(
    visit: &Visit,
    address: &Address<'_>,
    clock: &Clock,
    staff: &'a Staff,
) -> ShownPolls<'a> {
    let user_id = visit.member.session.user_id.as_str();
    let manages = visit.member.access.can_manage_settings();
    let polls = Polls::read(visit).await.polls;
    ShownPolls {
        list: polls
            .into_iter()
            .map(|poll| shown_poll(poll, user_id, manages, address, clock, staff))
            .collect(),
        address: address.to(PATH),
        people: picks(staff).filter(|person| person.id != user_id).collect(),
        tomorrow: clock.field(&(clock.now + TimeDelta::days(1))),
    }
}

fn shown_poll(
    poll: Poll,
    user_id: &str,
    manages: bool,
    address: &Address,
    clock: &Clock,
    staff: &Staff,
) -> ShownPoll {
    let kind = text(if poll.kind == MEETING {
        "dpoll_kind_meeting"
    } else {
        "dpoll_kind_call"
    });
    let is_open = poll.status == OPEN;
    let best = poll.scores.iter().copied().max().unwrap_or_default();
    let slots = poll.slots.iter().zip(&poll.scores).map(|(slot, score)| {
        let is_best = is_open && best > 0 && *score == best;
        shown_slot(&poll, slot, is_best, user_id, clock, staff)
    });
    let slots = slots.collect();
    ShownPoll {
        address: address.to(&format!("{PATH}/{}", poll.id)),
        title: poll.title,
        about: format!("{kind} · {} min", poll.duration_min),
        is_open,
        may_manage: manages || poll.creator_id == user_id,
        slots,
    }
}

fn shown_slot(
    poll: &Poll,
    slot: &DateTime<Utc>,
    is_best: bool,
    user_id: &str,
    clock: &Clock,
    staff: &Staff,
) -> ShownSlot {
    let who = |given: fn(&Vote) -> &[DateTime<Utc>]| -> Vec<&str> {
        let votes = poll.votes.iter().filter(|vote| given(vote).contains(slot));
        votes.map(|vote| vote.user_id.as_str()).collect()
    };
    let (yes, maybe) = (who(|vote| &vote.yes), who(|vote| &vote.maybe));
    let (answer, next) = if yes.contains(&user_id) {
        ("yes", "maybe")
    } else if maybe.contains(&user_id) {
        ("maybe", "no")
    } else {
        ("no", "yes")
    };
    let name = |id: &&'_ str| {
        let person = staff.members.iter().find(|person| person.user_id == *id);
        person.map_or_else(|| Cow::from((*id).to_owned()), Person::name)
    };
    let voters: Vec<_> = yes.iter().chain(&maybe).map(name).collect();
    let day = clock.date(slot);
    ShownSlot {
        value: written(slot),
        when: format!(
            "{} {} {}",
            short_weekday(day),
            short_day(day),
            clock.time(slot)
        ),
        counts: text_with(
            "dpoll_counts",
            &[
                ("yes", &yes.len().to_string()),
                ("maybe", &maybe.len().to_string()),
            ],
        ),
        voters: voters.join(", "),
        is_best,
        answer,
        next,
        is_chosen: poll.chosen_slot.as_ref() == Some(slot),
    }
}
