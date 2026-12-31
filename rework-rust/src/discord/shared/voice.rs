//! Who is in which voice channel, as Discord tells it: it can't be asked. A server it
//! hasn't described yet is unknown, not empty.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::prelude::{HashMap, HashSet, LazyLock};
use twilight_model::gateway::{event::Event, payload::incoming::GuildCreate};

use super::{voice_connection, voice_moves, voice_silence};

/// The channel of each member who is in one, by server.
pub type Places = HashMap<String, HashMap<String, String>>;

#[derive(Default)]
struct Known {
    places: Places,
    /// The servers kept from the last start, until Discord has sent what happened since.
    is_catching_up: HashSet<String>,
}

static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);

fn known() -> MutexGuard<'static, Known> {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keeps what the event says, in the order they come: before anything else is done of it.
/// Gives the channel the member was in until now.
pub fn note(event: &Event) -> Option<String> {
    voice_silence::note(event);
    voice_connection::note(event);
    match event {
        Event::GuildCreate(found) => {
            if let GuildCreate::Available(server) = &**found {
                let there = server.voice_states.iter().filter_map(|state| {
                    Some((state.user_id.to_string(), state.channel_id?.to_string()))
                });
                let guild_id = server.id.to_string();
                let mut known = known();
                known.is_catching_up.remove(&guild_id);
                known.places.insert(guild_id, there.collect());
            }
            None
        }
        // Back, it is described anew.
        Event::GuildDelete(left) => {
            let guild_id = left.id.to_string();
            let mut known = known();
            known.is_catching_up.remove(&guild_id);
            known.places.remove(&guild_id);
            None
        }
        Event::VoiceStateUpdate(state) => {
            let before = {
                let mut known = known();
                let server = known.places.get_mut(&state.guild_id?.to_string());
                let member_id = state.user_id.to_string();
                server.and_then(|server| match state.channel_id {
                    Some(channel_id) => server.insert(member_id, channel_id.to_string()),
                    None => server.remove(&member_id),
                })
            };
            voice_moves::note(state, before.as_deref());
            before
        }
        _ => None,
    }
}

/// To ask before anyone is said to be absent.
pub fn is_known(guild_id: &str) -> bool {
    let known = known();
    known.places.contains_key(guild_id) && !known.is_catching_up.contains(guild_id)
}

/// Bots included.
pub fn present_in(guild_id: &str, channel_id: &str) -> HashSet<String> {
    let known = known();
    let there = known.places.get(guild_id).into_iter().flatten();
    let there = there.filter(|(_, place)| *place == channel_id);
    there.map(|(member_id, _)| member_id.clone()).collect()
}

pub fn place_of(guild_id: &str, member_id: &str) -> Option<String> {
    known().places.get(guild_id)?.get(member_id).cloned()
}

/// Those of the servers `is_wanted` accepts, for a session another start will take up.
pub fn kept(is_wanted: impl Fn(&str) -> bool) -> Places {
    let known = known();
    let wanted = known
        .places
        .iter()
        .filter(|(guild_id, _)| is_wanted(guild_id));
    wanted
        .map(|(guild_id, there)| (guild_id.clone(), there.clone()))
        .collect()
}

pub fn restore(kept: Places) {
    let mut known = known();
    known.is_catching_up.extend(kept.keys().cloned());
    known.places.extend(kept);
}

/// Discord has sent all that happened to the servers `is_wanted` accepts meanwhile.
pub fn caught_up(is_wanted: impl Fn(&str) -> bool) {
    let left = &mut known().is_catching_up;
    left.retain(|guild_id| !is_wanted(guild_id));
}

/// A new session began: Discord describes each of these servers anew.
pub fn forget(is_wanted: impl Fn(&str) -> bool) {
    voice_silence::forget(&is_wanted);
    voice_connection::forget(&is_wanted);
    let mut known = known();
    known.places.retain(|guild_id, _| !is_wanted(guild_id));
    known.is_catching_up.retain(|guild_id| !is_wanted(guild_id));
}
