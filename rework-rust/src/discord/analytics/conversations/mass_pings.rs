//! What follows a mass mention (`massPingStatsService.ts`): the messages, the members who
//! write and those who leave in the hour after, against the hour before.
use runique::prelude::{Deserialize, HashMap, HashSet, Serialize, tracing};

const MINUTE_MS: i64 = 60 * 1000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
/// The first moment of the numbers of Discord, which hold when each was given.
const DISCORD_EPOCH_MS: i64 = 1_420_070_400_000;
/// By server, in an hour or two. Past it, all is forgotten rather than kept without end.
const MOST_MESSAGES: usize = 200_000;
/// By server, in an hour: the next ones aren't measured.
const MOST_PINGS: usize = 500;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub enum Kind {
    Everyone,
    Here,
    Role,
}

impl Kind {
    /// As it is written in the database.
    pub fn name(self) -> &'static str {
        match self {
            Self::Everyone => "everyone",
            Self::Here => "here",
            Self::Role => "role",
        }
    }
}

/// A message that mentions everybody, those who are there, or a role.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub struct Ping {
    /// That of the message.
    pub id: u64,
    pub channel: u64,
    pub author: u64,
    pub kind: Kind,
}

/// What happened on the server in an hour.
#[derive(Clone, Copy, Default, PartialEq, Deserialize, Serialize)]
pub struct Hour {
    pub messages: i32,
    /// How many different members wrote.
    pub active: i32,
    pub leaves: i32,
}

pub struct MeasuredPing {
    pub guild: u64,
    pub ping: Ping,
    /// `None` when the bot didn't see all of it.
    pub before: Option<Hour>,
    pub after: Hour,
}

/// When Discord gave this number, in milliseconds.
pub fn sent_at(id: u64) -> i64 {
    i64::try_from(id >> 22).unwrap_or(0) + DISCORD_EPOCH_MS
}

#[derive(Default, Deserialize, Serialize)]
struct Server {
    /// The number of each message, then its author.
    messages: Vec<(u64, u64)>,
    departures: Vec<i64>,
    /// Something before it wasn't seen.
    followed_from: Option<i64>,
    /// Those whose hour isn't over, with the hour before.
    pings: Vec<(Ping, Option<Hour>)>,
}

impl Server {
    fn count(&self, is_in: impl Fn(u64) -> bool, is_during: impl Fn(i64) -> bool) -> Hour {
        let messages = self.messages.iter().filter(|(id, _)| is_in(*id));
        let authors: Vec<u64> = messages.map(|(_, author)| *author).collect();
        let departures = self.departures.iter().filter(|at| is_during(**at));
        let number = |count: usize| i32::try_from(count).unwrap_or(i32::MAX);
        Hour {
            messages: number(authors.len()),
            active: number(authors.iter().collect::<HashSet<_>>().len()),
            leaves: number(departures.count()),
        }
    }

    /// The sixty whole minutes before this one.
    fn hour_before(&self, at: i64) -> Hour {
        let end = at.div_euclid(MINUTE_MS) * MINUTE_MS;
        let is_before = |at: i64| (end - HOUR_MS..end).contains(&at);
        self.count(|id| is_before(sent_at(id)), is_before)
    }

    /// The message that mentions isn't counted.
    fn hour_after(&self, ping: Ping) -> Hour {
        let start = sent_at(ping.id);
        let is_after = |at: i64| (start..=start + HOUR_MS).contains(&at);
        self.count(|id| id > ping.id && is_after(sent_at(id)), is_after)
    }

    fn is_empty(&self) -> bool {
        self.messages.is_empty()
            && self.departures.is_empty()
            && self.pings.is_empty()
            && self.followed_from.is_none()
    }
}

/// The last hours of each server.
#[derive(Default, Deserialize, Serialize)]
pub struct Pings(HashMap<u64, Server>);

impl Pings {
    fn server(&mut self, guild: u64) -> &mut Server {
        self.0.entry(guild).or_default()
    }

    pub fn add_message(&mut self, guild: u64, id: u64, author: u64) {
        let server = self.server(guild);
        if server.messages.len() >= MOST_MESSAGES {
            tracing::warn!(
                guild,
                "trop de messages en une heure, mentions non mesurées"
            );
            server.messages.clear();
            server.departures.clear();
            self.miss(guild, sent_at(id));
            return;
        }
        server.messages.push((id, author));
    }

    pub fn add_departure(&mut self, guild: u64, at: i64) {
        self.server(guild).departures.push(at);
    }

    /// `since` is when the bot began to follow what happens, on any server.
    pub fn add(&mut self, guild: u64, ping: Ping, since: i64) {
        let at = sent_at(ping.id);
        let server = self.server(guild);
        if server.pings.len() >= MOST_PINGS {
            tracing::warn!(
                guild,
                "trop de mentions de masse, celle-ci n'est pas mesurée"
            );
            return;
        }
        let since = server.followed_from.map_or(since, |from| from.max(since));
        let before = (at - since >= HOUR_MS).then(|| server.hour_before(at));
        server.pings.push((ping, before));
    }

    /// The bot knows nothing of what came before.
    pub fn follow_from(&mut self, guild: u64, from: i64) {
        let server = self.server(guild);
        let known = server.followed_from.unwrap_or(from);
        server.followed_from = Some(known.max(from));
    }

    /// Something happened that couldn't be counted: the hours it is in would be wrong.
    pub fn miss(&mut self, guild: u64, at: i64) {
        self.follow_from(guild, at);
        self.server(guild).pings.clear();
    }

    pub fn forget(&mut self, guild: u64) {
        self.0.remove(&guild);
    }

    /// Gives the mentions whose hour is over, and forgets what no other needs.
    pub fn finish(&mut self, now: i64) -> Vec<MeasuredPing> {
        let mut measured = Vec::new();
        self.0.retain(|guild, server| {
            let is_over = |ping: &Ping| now - sent_at(ping.id) > HOUR_MS;
            for (ping, before) in &server.pings {
                if is_over(ping) {
                    measured.push(MeasuredPing {
                        guild: *guild,
                        ping: *ping,
                        before: *before,
                        after: server.hour_after(*ping),
                    });
                }
            }
            server.pings.retain(|(ping, _)| !is_over(ping));

            // Two minutes more: one may still be on its way.
            let of_next = now - HOUR_MS - 2 * MINUTE_MS;
            let of_pings = server.pings.iter().map(|(ping, _)| sent_at(ping.id));
            let oldest = of_pings.fold(of_next, i64::min);
            server.messages.retain(|(id, _)| sent_at(*id) >= oldest);
            server.departures.retain(|at| *at >= oldest);
            server.followed_from = server.followed_from.filter(|from| *from >= of_next);
            !server.is_empty()
        });
        measured
    }
}
