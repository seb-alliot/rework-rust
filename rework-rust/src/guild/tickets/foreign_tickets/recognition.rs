//! Tells a ticket another bot opened from what Discord keeps of it: the name of the
//! channel, its category, its topic, its rules and its messages. Asks nothing.
// Bot: ticketImportDetect.ts.
use std::collections::HashSet;

use runique::prelude::*;

use base_writing::{format::without_accents, sent_values::cut_text};
use entities_support::ticket::TicketStatus;

const LONGEST_DESCRIPTION: usize = 1000;

/// A message of the channel.
pub(super) struct Said {
    pub author_id: String,
    pub is_bot: bool,
    pub at: NaiveDateTime,
    /// Its text, those of its embeds and of its components, not the names of its buttons.
    pub text: String,
    /// The members it mentions.
    pub mentions: Vec<String>,
}

pub(super) struct Facts<'a> {
    pub name: &'a str,
    /// The category of a channel, the channel of a thread.
    pub parent_name: Option<&'a str>,
    pub topic: Option<&'a str>,
    /// A thread archived or locked.
    pub is_archived: bool,
    /// The members the rules of the channel let in, without the bots.
    pub let_in: Vec<String>,
    /// The first messages, then the last ones, each from the oldest.
    pub first: Vec<Said>,
    pub last: Vec<Said>,
    /// What can't be who opened it: bots, channels, roles, the server.
    pub excluded: HashSet<String>,
}

/// What tells who opened the ticket.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Clue {
    Topic,
    Message,
    Rules,
    FirstMessage,
}

impl Clue {
    pub fn name(self) -> &'static str {
        match self {
            Self::Topic => "topic",
            Self::Message => "message",
            Self::Rules => "permission",
            Self::FirstMessage => "firstMessage",
        }
    }
}

pub(super) struct Recognised {
    pub status: TicketStatus,
    pub opener_id: String,
    pub clue: Clue,
    /// Not when a weak clue alone tells the ticket: shown, not ticked.
    pub is_sure: bool,
    pub claimed_by: Option<String>,
    pub closed_by: Option<String>,
    pub closed_at: Option<NaiveDateTime>,
    pub description: String,
    pub bot_id: Option<String>,
    /// When, and by whom.
    pub first_response: Option<(NaiveDateTime, String)>,
    pub last_of_member: Option<NaiveDateTime>,
    pub last_of_staff: Option<NaiveDateTime>,
}

macro_rules! patterns {
    ($($name:ident = $pattern:expr;)*) => {
        $(static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new($pattern).expect("the pattern is valid"));)*
    };
}

// On texts without accents nor capitals.
patterns! {
    TICKET_NAME = r"(^|[^a-z])(ticket|closed|claimed|ferme)s?([-_・│| ]|[0-9]|$)";
    CLOSED_NAME = r"(^|[^a-z])(closed|ferme)s?([-_・│| ]|[0-9]|$)";
    // The channels a bot of tickets works with, which aren't tickets.
    SERVICE_NAME = r"(log|transcript|panel|create|open-a|ouvrir|creer|creation)";
    TICKET_CATEGORY = r"(ticket|support)";
    CLOSED_CATEGORY = r"(closed|ferme|archive|clotur|\bclos\b)";
    REOPENED = r"re-?opened|(rouvert|reouvert) par|ticket (rouvert|reouvert)";
    CLOSED = r"closed by|ticket (has been |was |is |is now )?closed|ticket (a ete )?(ferme|cloture)|(ferme|cloture) par";
    UNCLAIMED = r"unclaimed|released (this|the) ticket|n'est plus pris en charge";
    CLAIMED = r"claimed by|has claimed|ticket claimed|pris en charge par|reclame par|s'occupe (de )?(ce|votre) ticket";
    MENTION = r"<@!?([0-9]{17,20})>";
    IDENTIFIER = r"\b[0-9]{17,20}\b";
}

/// Whether the messages of the channel are worth reading.
pub(super) fn looks_like_ticket(
    name: &str,
    parent_name: Option<&str>,
    topic: Option<&str>,
) -> bool {
    let name = without_accents(name);
    if SERVICE_NAME.is_match(&name) {
        return false;
    }
    TICKET_NAME.is_match(&name)
        || parent_name.is_some_and(|parent| TICKET_CATEGORY.is_match(&without_accents(parent)))
        || topic.is_some_and(|topic| without_accents(topic).contains("ticket"))
}

impl Facts<'_> {
    /// The first member `message` mentions.
    fn mentioned(&self, message: &Said) -> Option<String> {
        let in_text = MENTION.captures_iter(&message.text);
        let in_text = in_text.filter_map(|found| Some(found.get(1)?.as_str()));
        let all = message.mentions.iter().map(String::as_str).chain(in_text);
        let mut all = all.filter(|id| !self.excluded.contains(*id));
        all.next().map(str::to_string)
    }

    fn opener(&self) -> Option<(String, Clue)> {
        let mut in_topic = IDENTIFIER.find_iter(self.topic.unwrap_or_default());
        if let Some(id) = in_topic.find(|id| !self.excluded.contains(id.as_str())) {
            return Some((id.as_str().to_string(), Clue::Topic));
        }
        let mut of_bots = self.first.iter().filter(|message| message.is_bot);
        if let Some(id) = of_bots.find_map(|message| self.mentioned(message)) {
            return Some((id, Clue::Message));
        }
        // Several were let in by hand: nothing tells which one opened it.
        if let [only] = self.let_in.as_slice() {
            return Some((only.clone(), Clue::Rules));
        }
        let member = self.first.iter().find(|message| !message.is_bot);
        member.map(|message| (message.author_id.clone(), Clue::FirstMessage))
    }
}

/// The ticket of the channel, `None` when it isn't one. `is_chosen`: the server named its
/// category, it no longer has to look like a ticket.
pub(super) fn recognise(facts: &Facts<'_>, is_chosen: bool) -> Option<Recognised> {
    let name = without_accents(facts.name);
    let category = without_accents(facts.parent_name.unwrap_or_default());
    let mut first = facts.first.iter();
    let welcome =
        first.find(|message| message.is_bot && without_accents(&message.text).contains("ticket"));
    let is_of_service = SERVICE_NAME.is_match(&name);
    let is_named = TICKET_NAME.is_match(&name) && !is_of_service;
    let is_in_category = TICKET_CATEGORY.is_match(&category) && !is_of_service;
    if !is_chosen && !is_named && welcome.is_none() && !is_in_category {
        return None;
    }
    let (opener_id, clue) = facts.opener()?;

    let mut messages: Vec<&Said> = facts.first.iter().chain(&facts.last).collect();
    messages.sort_by_key(|message| message.at);

    let mut closed = None;
    let mut closed_by = None;
    let mut closed_at = None;
    let mut claimed_by = None;
    let mut first_response = None;
    let mut last_of_member = None;
    let mut last_of_staff = None;
    for message in &messages {
        if !message.is_bot {
            if message.author_id == opener_id {
                last_of_member = Some(message.at);
            } else {
                first_response.get_or_insert_with(|| (message.at, message.author_id.clone()));
                last_of_staff = Some(message.at);
            }
            continue;
        }
        let text = without_accents(&message.text).replace(['*', '_', '`', '~'], "");
        if REOPENED.is_match(&text) {
            closed = Some(false);
            closed_by = None;
            closed_at = None;
        } else if CLOSED.is_match(&text) {
            closed = Some(true);
            closed_by = facts.mentioned(message);
            closed_at = Some(message.at);
        } else if UNCLAIMED.is_match(&text) {
            claimed_by = None;
        } else if CLAIMED.is_match(&text) {
            claimed_by = facts.mentioned(message).or(claimed_by);
        }
    }

    // What the bot said counts first; else the name, the category or the thread put away.
    let is_closed = closed.unwrap_or_else(|| {
        facts.is_archived || CLOSED_NAME.is_match(&name) || CLOSED_CATEGORY.is_match(&category)
    });
    let of_opener = || {
        facts
            .first
            .iter()
            .find(|message| message.author_id == opener_id)
    };
    let description = welcome.or_else(of_opener);
    let description = description.map_or("", |message| message.text.trim());
    let bot = welcome.or_else(|| facts.first.iter().find(|message| message.is_bot));
    Some(Recognised {
        status: match (is_closed, &claimed_by) {
            (true, _) => TicketStatus::Closed,
            (false, Some(_)) => TicketStatus::Claimed,
            (false, None) => TicketStatus::Open,
        },
        clue,
        is_sure: clue != Clue::FirstMessage && (is_named || welcome.is_some()),
        claimed_by,
        closed_by: closed_by.filter(|_| is_closed),
        closed_at: closed_at
            .or_else(|| messages.last().map(|message| message.at))
            .filter(|_| is_closed),
        description: cut_text(description, LONGEST_DESCRIPTION).to_string(),
        bot_id: bot.map(|message| message.author_id.clone()),
        first_response,
        last_of_member,
        last_of_staff,
        opener_id,
    })
}
