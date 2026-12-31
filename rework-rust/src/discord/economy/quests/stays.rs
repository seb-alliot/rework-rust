//! The minutes spent in voice, from one channel to the next.
use std::sync::{Mutex, PoisonError};

use runique::prelude::{HashMap, LazyLock};
use twilight_model::voice::VoiceState;

use discord_shared::voice_moves;

const A_MINUTE: i64 = 60;

/// By server and member, the seconds left over from the channels they went through: short
/// stays add up until they leave.
static LEFT_OVER: LazyLock<Mutex<HashMap<(u64, u64), i64>>> = LazyLock::new(Mutex::default);

pub struct Stay {
    /// The one they left.
    pub channel: u64,
    pub minutes: i64,
}

/// The stay the event ends, by leaving or by going to another channel. `None` without a
/// whole minute to count, or when the bot didn't see it begin.
pub fn ended(state: &VoiceState, before: Option<&str>) -> Option<Stay> {
    let seen = voice_moves::told_by(state, before)?;
    let member = (state.guild_id?.get(), state.user_id.get());
    let mut left_over = LEFT_OVER.lock().unwrap_or_else(PoisonError::into_inner);
    let earlier = left_over.remove(&member);
    let channel = before?.parse().ok()?;
    let stayed = (seen.at - seen.there_since?).num_seconds();
    let seconds = stayed + earlier.unwrap_or_default();
    if state.channel_id.is_some() {
        left_over.insert(member, seconds % A_MINUTE);
    }
    let minutes = seconds / A_MINUTE;
    (minutes > 0).then_some(Stay { channel, minutes })
}
