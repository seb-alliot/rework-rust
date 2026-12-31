//! Who waits for the voice, a line by server: only in memory, a member the bot forgets
//! when it stops has the picture later.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::prelude::{HashMap, LazyLock};

#[derive(Default)]
struct Line {
    /// In the order they came; who is being served stays first until the end of their turn.
    members: Vec<String>,
    is_served: bool,
    turn: Option<Turn>,
}

/// The only member the channel is open to.
struct Turn {
    user_id: String,
    can_ask_again: bool,
    has_asked_again: bool,
}

static LINES: LazyLock<Mutex<HashMap<String, Line>>> = LazyLock::new(Mutex::default);

fn lines() -> MutexGuard<'static, HashMap<String, Line>> {
    LINES.lock().unwrap_or_else(PoisonError::into_inner)
}

pub enum Refused {
    AlreadyIn,
    Full,
}

/// What becomes of who asks for their code again.
pub enum Again {
    /// It is said once more, where they are.
    Now,
    /// They had their share: they come back through the line, after this turn.
    TooMany,
    NotTheirTurn,
}

/// Whether the member waits, or is being served.
pub fn is_in(guild_id: &str, user_id: &str) -> bool {
    let lines = lines();
    lines.get(guild_id).is_some_and(|line| line.has(user_id))
}

/// Who is being served included.
pub fn length(guild_id: &str) -> usize {
    lines().get(guild_id).map_or(0, |line| line.members.len())
}

pub fn is_turn_of(guild_id: &str, user_id: &str) -> bool {
    let lines = lines();
    let turn = lines.get(guild_id).and_then(|line| line.turn.as_ref());
    turn.is_some_and(|turn| turn.user_id == user_id)
}

/// Gives the place of the member, from 1.
pub(super) fn enter(guild_id: &str, user_id: &str, most: usize) -> Result<usize, Refused> {
    let mut lines = lines();
    let line = lines.entry(guild_id.to_string()).or_default();
    if line.has(user_id) {
        return Err(Refused::AlreadyIn);
    }
    if line.members.len() >= most {
        return Err(Refused::Full);
    }
    line.members.push(user_id.to_string());
    Ok(line.members.len())
}

pub(super) fn leave(guild_id: &str, user_id: &str) {
    if let Some(line) = lines().get_mut(guild_id) {
        line.members.retain(|member| member != user_id);
    }
}

pub(super) fn first(guild_id: &str) -> Option<String> {
    lines().get(guild_id)?.members.first().cloned()
}

/// Empties the line, and gives who was in it.
pub(super) fn empty(guild_id: &str) -> Vec<String> {
    let mut lines = lines();
    let line = lines.get_mut(guild_id);
    line.map_or_else(Vec::new, |line| std::mem::take(&mut line.members))
}

/// `false` when somebody serves the line already.
pub(super) fn begin_service(guild_id: &str) -> bool {
    let mut lines = lines();
    let line = lines.entry(guild_id.to_string()).or_default();
    !std::mem::replace(&mut line.is_served, true)
}

/// `false` when somebody came meanwhile: they would wait for nobody.
pub(super) fn end_service(guild_id: &str) -> bool {
    let mut lines = lines();
    let is_empty = lines
        .get(guild_id)
        .is_none_or(|line| line.members.is_empty());
    if is_empty {
        lines.remove(guild_id);
    }
    is_empty
}

/// Forgets the line, whoever is in it.
pub(super) fn forget(guild_id: &str) {
    lines().remove(guild_id);
}

pub(super) fn begin_turn(guild_id: &str, user_id: &str) {
    let mut lines = lines();
    let line = lines.entry(guild_id.to_string()).or_default();
    line.turn = Some(Turn {
        user_id: user_id.to_string(),
        can_ask_again: false,
        has_asked_again: false,
    });
}

/// The member goes, and the channel is nobody's.
pub(super) fn end_turn(guild_id: &str, user_id: &str) {
    if let Some(line) = lines().get_mut(guild_id) {
        line.members.retain(|member| member != user_id);
        line.turn = None;
    }
}

pub(super) fn let_ask_again(guild_id: &str, can_ask_again: bool) {
    if let Some(turn) = turn_of(&mut lines(), guild_id) {
        turn.can_ask_again = can_ask_again;
    }
}

/// Pressed while the code is said, the button counts too.
pub(super) fn ask_again(guild_id: &str, user_id: &str) -> Again {
    let mut lines = lines();
    match turn_of(&mut lines, guild_id) {
        Some(turn) if turn.user_id != user_id => Again::NotTheirTurn,
        Some(turn) if turn.can_ask_again => {
            turn.has_asked_again = true;
            Again::Now
        }
        Some(_) => Again::TooMany,
        None => Again::NotTheirTurn,
    }
}

/// Whether the code was asked for again, once by request.
pub(super) fn take_request(guild_id: &str) -> bool {
    let mut lines = lines();
    let turn = turn_of(&mut lines, guild_id);
    turn.is_some_and(|turn| std::mem::take(&mut turn.has_asked_again))
}

fn turn_of<'a>(lines: &'a mut HashMap<String, Line>, guild_id: &str) -> Option<&'a mut Turn> {
    lines.get_mut(guild_id)?.turn.as_mut()
}

impl Line {
    fn has(&self, user_id: &str) -> bool {
        let is_served = self
            .turn
            .as_ref()
            .is_some_and(|turn| turn.user_id == user_id);
        is_served || self.members.iter().any(|member| member == user_id)
    }
}
