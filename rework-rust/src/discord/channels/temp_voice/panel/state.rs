//! What the panel says of a channel, at one instant.
use discord_shared::voices::voice;
use guild_temp_voice::{
    open::TempChannel, renaming::Quota, rights::Visibility, writing::WriteMode,
};

use crate::{
    around::{Around, now_in_ms},
    channel::{OnDiscord, held::may_everyone_write},
    writing::roles::reserved_role,
};

pub struct State {
    pub owner_id: String,
    pub is_locked: bool,
    /// The role it is reserved for.
    pub reserved_for: Option<String>,
    /// Bots included: they take a seat too.
    pub occupants: usize,
    /// 0 for any number.
    pub seats: u32,
    pub write_mode: WriteMode,
    pub trusted: usize,
    pub banned: usize,
    pub visibility: Visibility,
    pub renames: Quota,
    /// When it was read, in milliseconds.
    pub read_at: i64,
}

impl State {
    pub async fn read(around: &Around, channel: &OnDiscord, open: &TempChannel) -> Self {
        let rules = &channel.rules;
        let owner_id = open.owner_id.as_str();
        let banned = rules.banned();
        let read_at = now_in_ms();
        Self {
            is_locked: rules.is_locked(),
            reserved_for: reserved_role(around, &channel.id).await,
            occupants: voice::present_in(&around.guild_id, &channel.id).len(),
            seats: channel.seats,
            write_mode: WriteMode::in_fact(open, rules, may_everyone_write(around.server(), rules)),
            trusted: rules.trusted(owner_id).len(),
            banned: banned.iter().filter(|id| *id != owner_id).count(),
            visibility: open.visibility_in_fact(&around.generators),
            renames: open.renames.quota(read_at),
            read_at,
            owner_id: owner_id.to_string(),
        }
    }

    /// `None` when any number may enter.
    pub fn seats_left(&self) -> Option<usize> {
        let seats = self.seats as usize;
        (seats > 0).then(|| seats.saturating_sub(self.occupants))
    }
}
