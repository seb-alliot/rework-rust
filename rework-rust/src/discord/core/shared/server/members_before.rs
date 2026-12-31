//! What each member was before the change Discord tells of: it only says what they are now.
//! They are met one by one, as they act.
use std::{
    mem,
    sync::{Mutex, MutexGuard},
};

use runique::prelude::{AEngine, HashMap, LazyLock};
use twilight_model::{
    gateway::{event::Event, payload::incoming::MemberUpdate},
    guild::{Guild, Member, PartialMember},
    id::{Id, marker::RoleMarker},
    util::Timestamp,
};

use crate::module::Heard;
use base_locks::LockAnyway;
use base_redis::member_directory;

/// Past it, all are forgotten rather than kept without end.
const MOST_KEPT: usize = 200_000;

#[derive(Clone)]
pub struct State {
    pub roles: Vec<u64>,
    pub nick: Option<String>,
    pub is_boosting: bool,
    pub silenced_until: Option<Timestamp>,
}

impl State {
    fn new(
        roles: &[Id<RoleMarker>],
        nick: Option<&String>,
        boosts_since: Option<Timestamp>,
        silenced_until: Option<Timestamp>,
    ) -> Self {
        Self {
            roles: roles.iter().map(|id| id.get()).collect(),
            nick: nick.cloned(),
            is_boosting: boosts_since.is_some(),
            silenced_until,
        }
    }
}

impl From<&MemberUpdate> for State {
    fn from(member: &MemberUpdate) -> Self {
        Self::new(
            &member.roles,
            member.nick.as_ref(),
            member.premium_since,
            member.communication_disabled_until,
        )
    }
}

impl From<&Member> for State {
    fn from(member: &Member) -> Self {
        Self::new(
            &member.roles,
            member.nick.as_ref(),
            member.premium_since,
            member.communication_disabled_until,
        )
    }
}

impl From<&PartialMember> for State {
    fn from(member: &PartialMember) -> Self {
        Self::new(
            &member.roles,
            member.nick.as_ref(),
            member.premium_since,
            member.communication_disabled_until,
        )
    }
}

/// What a member was before what is heard of them.
enum Before {
    Known(State),
    Unknown,
    /// A later event was handled first, and told of this change too.
    Told,
}

struct Kept {
    state: State,
    /// What they were until then: each module that listens to the event asks for it.
    was: Option<State>,
    /// The turn of the event it comes from: see `Heard::turn`.
    turn: u64,
}

/// By server and member.
type Memory = HashMap<(u64, u64), Kept>;

static MEMORY: LazyLock<Mutex<Memory>> = LazyLock::new(Mutex::default);

fn memory() -> MutexGuard<'static, Memory> {
    let mut memory = MEMORY.lock_anyway();
    if memory.len() >= MOST_KEPT {
        memory.clear();
    }
    memory
}

/// Keeps what the member is now, and gives what they were.
fn change(guild: u64, member: u64, state: State, turn: u64) -> Before {
    let mut memory = memory();
    match memory.get_mut(&(guild, member)) {
        Some(known) if known.turn > turn => Before::Told,
        Some(known) if known.turn == turn => match &known.was {
            Some(was) => Before::Known(was.clone()),
            None => Before::Unknown,
        },
        Some(known) => {
            let was = mem::replace(&mut known.state, state);
            known.turn = turn;
            known.was = Some(was.clone());
            Before::Known(was)
        }
        None => {
            let was = None;
            memory.insert((guild, member), Kept { state, was, turn });
            Before::Unknown
        }
    }
}

/// What the member was, then what they are. `None` when nobody knows what changed.
pub async fn changed(heard: &Heard, update: &MemberUpdate) -> Option<(State, State)> {
    // Before anything is waited for: the next update may follow at once.
    let now = State::from(update);
    let (guild, member) = (update.guild_id.get(), update.user.id.get());
    let was = match change(guild, member, now.clone(), heard.turn) {
        Before::Known(was) => was,
        Before::Told => return None,
        Before::Unknown => {
            let (guild_id, user_id) = (guild.to_string(), member.to_string());
            written_down(&heard.engine, &guild_id, &user_id, &now).await?
        }
    };
    Some((was, now))
}

/// Those of `these` that aren't among `others`.
pub fn missing_from(others: &[u64], these: &[u64]) -> Vec<String> {
    let missing = these.iter().filter(|id| !others.contains(id));
    missing.map(ToString::to_string).collect()
}

pub fn arrive(guild: u64, member: &Member, turn: u64) {
    change(guild, member.user.id.get(), State::from(member), turn);
}

/// Keeps what a member who does something is, unless it is known: `change` then follows them,
/// and this event may be older.
fn meet(guild: u64, member: u64, state: impl Into<State>, turn: u64) {
    let mut memory = memory();
    let known = memory.entry((guild, member));
    known.or_insert_with(|| Kept {
        state: state.into(),
        was: None,
        turn,
    });
}

pub fn meet_who_acts(heard: &Heard) {
    let Some(guild) = heard.event.guild_id().map(|id| id.get()) else {
        return;
    };
    let turn = heard.turn;
    match &heard.event {
        Event::MessageCreate(message) => {
            if let Some(member) = &message.member {
                meet(guild, message.author.id.get(), member, turn);
            }
        }
        Event::InteractionCreate(asked) => {
            if let (Some(member), Some(id)) = (&asked.member, asked.author_id()) {
                meet(guild, id.get(), member, turn);
            }
        }
        Event::ReactionAdd(added) => {
            if let Some(member) = &added.member {
                meet(guild, member.user.id.get(), member, turn);
            }
        }
        Event::VoiceStateUpdate(state) => {
            if let Some(member) = &state.member {
                meet(guild, member.user.id.get(), member, turn);
            }
        }
        _ => {}
    }
}

/// Those Discord describes with the server, when the bot connects.
pub fn learn(server: &Guild, turn: u64) {
    for member in &server.members {
        arrive(server.id.get(), member, turn);
    }
}

pub fn forget(guild: u64, member: u64) {
    memory().remove(&(guild, member));
}

pub fn forget_server(guild: u64) {
    memory().retain(|(server, _), _| *server != guild);
}

/// Discord doesn't tell those who had a role that it is gone.
pub fn forget_role(guild: u64, role: u64) {
    for ((server, _), member) in &mut *memory() {
        if *server == guild {
            member.state.roles.retain(|id| *id != role);
        }
    }
}

/// The roles and the boost the TypeScript bot wrote in Redis, for a member never met; the
/// rest as it is `now`, for want of knowing. That bot hears of the same change: when it was
/// faster, nothing is new.
async fn written_down(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    now: &State,
) -> Option<State> {
    let mut found = member_directory::members(engine, guild_id, &[user_id]).await;
    let member = found.remove(user_id).filter(|member| member.on_server)?;
    let roles = member.roles.iter().filter_map(|id| id.parse().ok());
    Some(State {
        roles: roles.collect(),
        is_boosting: member.boosting_since.is_some(),
        ..now.clone()
    })
}
