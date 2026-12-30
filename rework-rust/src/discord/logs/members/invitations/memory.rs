//! Which invitation each newcomer used: Discord only tells how many times each was, so the
//! counts are compared with those known before.
use std::{
    collections::VecDeque,
    sync::{Mutex, PoisonError},
    time::Instant,
};

use runique::{chrono::TimeDelta, prelude::*, tokio::sync::Mutex as Turn};

use super::invite::Invite;
use crate::LOGS;
use base_database::db::now;
use base_discord::{DiscordError, server_content::invitations};
use discord_shared::owner;

/// How long a use waits for its newcomer, and an invitation that is gone for its last one.
const WAITS_FOR: TimeDelta = TimeDelta::seconds(15);
/// More uses at once are those of members who came unseen.
const MOST_OWED: usize = 50;
/// A server that doesn't let the bot see its invitations isn't asked every minute.
const REFUSED_FOR: Duration = Duration::from_secs(3600);

struct Known {
    invite: Invite,
    gone_at: Option<NaiveDateTime>,
}

#[derive(Default)]
struct Server {
    /// By code. `None` until they are read once: nothing can be compared before.
    invites: Option<HashMap<String, Known>>,
    /// The uses whose newcomer isn't known yet.
    owed: VecDeque<(Invite, NaiveDateTime)>,
    /// How many newcomers these uses couldn't be told apart for.
    unplaced: usize,
    refused_at: Option<Instant>,
    /// Which time the bot had the module: see [`owner::times_taken`].
    taken: u32,
}

/// One newcomer of a server at a time: each takes its own use.
static SERVERS: LazyLock<Mutex<HashMap<u64, Arc<Turn<Server>>>>> = LazyLock::new(Mutex::default);

fn server(guild: u64) -> Arc<Turn<Server>> {
    let mut servers = SERVERS.lock().unwrap_or_else(PoisonError::into_inner);
    servers.entry(guild).or_default().clone()
}

/// The module is off there: what is known is soon out of date.
pub fn forget(guild: u64) {
    let mut servers = SERVERS.lock().unwrap_or_else(PoisonError::into_inner);
    servers.remove(&guild);
}

async fn read(guild: u64) -> Result<Vec<Invite>, DiscordError> {
    let found = invitations::of_server(&guild.to_string()).await?;
    Ok(found.into_iter().map(Invite::from).collect())
}

/// `None` when nothing tells, or when several invitations may be the one: a wrong guess
/// could turn the wrong person away.
pub async fn used_by_newcomer(guild: u64) -> Option<Invite> {
    let server = server(guild);
    let mut server = server.lock().await;
    server.forget_if_out_of_date();
    match read(guild).await {
        Ok(current) => server.compare_with(current, now()),
        Err(error) => {
            tracing::debug!(%error, guild, "invitations illisibles à une arrivée");
            return None;
        }
    }
    server.next_used(now())
}

/// Reads the invitations of a server for the first time; `None` when they are known, or
/// can't be.
pub async fn first_read(guild: u64) -> Option<Vec<Invite>> {
    let server = server(guild);
    let mut server = server.lock().await;
    server.forget_if_out_of_date();
    let was_refused = server
        .refused_at
        .is_some_and(|at| at.elapsed() < REFUSED_FOR);
    if server.invites.is_some() || was_refused {
        return None;
    }
    match read(guild).await {
        Ok(current) => {
            server.compare_with(current.clone(), now());
            Some(current)
        }
        Err(error) => {
            if matches!(error, DiscordError::Refused(_)) {
                server.refused_at = Some(Instant::now());
            }
            tracing::debug!(%error, guild, "invitations illisibles");
            None
        }
    }
}

pub async fn learn(guild: u64, invite: Invite) {
    let server = server(guild);
    let mut server = server.lock().await;
    server.forget_if_out_of_date();
    if let Some(invites) = &mut server.invites {
        let known = Known {
            invite,
            gone_at: None,
        };
        // A newcomer may already have used it.
        invites.entry(known.invite.code.clone()).or_insert(known);
    }
}

/// Kept a moment: the newcomer who used it up may only come now.
pub async fn mark_gone(guild: u64, code: &str) {
    let server = server(guild);
    let mut server = server.lock().await;
    let known = server
        .invites
        .as_mut()
        .and_then(|invites| invites.get_mut(code));
    if let Some(known) = known {
        known.gone_at.get_or_insert_with(now);
    }
}

impl Server {
    /// The TypeScript bot had the module in between.
    fn forget_if_out_of_date(&mut self) {
        let taken = owner::times_taken(LOGS);
        if self.taken != taken {
            *self = Self {
                taken,
                ..Self::default()
            };
        }
    }

    fn compare_with(&mut self, current: Vec<Invite>, at: NaiveDateTime) {
        let mut before = self.invites.take();
        let mut there = HashMap::new();
        for invite in current {
            if let Some(before) = &mut before {
                let known = before.remove(&invite.code);
                let uses = known.map_or(0, |known| known.invite.uses);
                let more = usize::try_from(invite.uses - uses).unwrap_or(0);
                let more = Ord::min(more, MOST_OWED);
                self.owed.extend((0..more).map(|_| (invite.clone(), at)));
            }
            let known = Known {
                invite,
                gone_at: None,
            };
            there.insert(known.invite.code.clone(), known);
        }
        for (code, mut known) in before.into_iter().flatten() {
            let gone_at = *known.gone_at.get_or_insert(at);
            if at - gone_at < WAITS_FOR {
                there.insert(code, known);
            }
        }
        self.invites = Some(there);
    }

    fn next_used(&mut self, at: NaiveDateTime) -> Option<Invite> {
        self.owed.retain(|(_, since)| at - *since < WAITS_FOR);
        let Some((first, _)) = self.owed.front() else {
            self.unplaced = 0;
            return self.take_used_up(at);
        };
        if self.owed.iter().all(|(other, _)| other.code == first.code) {
            self.unplaced = 0;
            return self.owed.pop_front().map(|(invite, _)| invite);
        }
        self.unplaced += 1;
        if self.unplaced >= self.owed.len() {
            self.owed.clear();
            self.unplaced = 0;
        }
        None
    }

    /// Its last use makes an invitation disappear.
    fn take_used_up(&mut self, at: NaiveDateTime) -> Option<Invite> {
        let invites = self.invites.as_mut()?;
        let is_used_up = |known: &&Known| {
            let invite = &known.invite;
            let had_one_left = invite
                .max_uses
                .is_some_and(|most| most > 0 && invite.uses + 1 >= most);
            known.gone_at.is_some() && had_one_left && invite.expires_at.is_none_or(|end| end > at)
        };
        let mut used_up = invites.values().filter(is_used_up);
        let code = used_up.next()?.invite.code.clone();
        if used_up.next().is_some() {
            return None;
        }
        invites.remove(&code).map(|known| known.invite)
    }
}
