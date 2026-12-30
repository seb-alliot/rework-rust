//! Who is muted or deafened in voice, by themselves or by the server, as Discord tells it
//! with each change. A session taken up again describes nobody: Discord is then asked.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::prelude::{Deserialize, HashMap, LazyLock};
use twilight_model::{
    gateway::{event::Event, payload::incoming::GuildCreate},
    voice::VoiceState,
};

use super::voice;
use base_discord::{DiscordError, requests::api::as_bot};

#[derive(Clone, Copy)]
pub struct Silence {
    pub is_muted: bool,
    pub is_deafened: bool,
}

/// The silence of each member who is in voice, by server.
type Known = HashMap<String, HashMap<String, Silence>>;

static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);

fn known() -> MutexGuard<'static, Known> {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Called by [`voice::note`], for the events to be read in the order they come.
pub(super) fn note(event: &Event) {
    match event {
        Event::GuildCreate(found) => {
            if let GuildCreate::Available(server) = &**found {
                let there = server.voice_states.iter();
                let there = there.filter(|state| state.channel_id.is_some());
                let there = there.map(|state| (state.user_id.to_string(), silence_of(state)));
                known().insert(server.id.to_string(), there.collect());
            }
        }
        Event::GuildDelete(left) => {
            known().remove(&left.id.to_string());
        }
        Event::VoiceStateUpdate(state) => {
            let Some(guild_id) = state.guild_id else {
                return;
            };
            let member_id = state.user_id.to_string();
            let mut known = known();
            let server = known.entry(guild_id.to_string()).or_default();
            if state.channel_id.is_some() {
                server.insert(member_id, silence_of(state));
            } else {
                server.remove(&member_id);
            }
        }
        _ => {}
    }
}

/// See [`voice::forget`].
pub(super) fn forget(is_wanted: impl Fn(&str) -> bool) {
    known().retain(|guild_id, _| !is_wanted(guild_id));
}

fn silence_of(state: &VoiceState) -> Silence {
    Silence {
        is_muted: state.self_mute || state.mute,
        is_deafened: state.self_deaf || state.deaf,
    }
}

/// The silence of a member who is in voice.
pub async fn of(guild_id: &str, member_id: &str) -> Result<Silence, DiscordError> {
    #[derive(Deserialize)]
    struct Described {
        mute: bool,
        deaf: bool,
        self_mute: bool,
        self_deaf: bool,
    }

    let noted = known()
        .get(guild_id)
        .and_then(|server| server.get(member_id))
        .copied();
    if let Some(silence) = noted {
        return Ok(silence);
    }
    let state: Described = as_bot(&format!("/guilds/{guild_id}/voice-states/{member_id}")).await?;
    let silence = Silence {
        is_muted: state.self_mute || state.mute,
        is_deafened: state.self_deaf || state.deaf,
    };
    // What came meanwhile is newer, and who left isn't there any more.
    if voice::place_of(guild_id, member_id).is_some() {
        let mut known = known();
        let server = known.entry(guild_id.to_string()).or_default();
        return Ok(*server.entry(member_id.to_string()).or_insert(silence));
    }
    Ok(silence)
}
