//! What a generator sets for the channels it opens. The page reads the same JSON with the
//! same rules: they are in `guild_channels`.
use runique::prelude::serde_json::Value;

use crate::{names::named, rights::Visibility, writing::WriteMode};
use base_discord::rights::permissions::{
    DEAFEN_MEMBERS, MANAGE_CHANNELS, MANAGE_MESSAGES, MOVE_MEMBERS, MUTE_MEMBERS,
};
pub use guild_channels::management::temp_voice_policy::MOST_SEATS;
use guild_channels::management::temp_voice_policy::policy;

named! {
    /// What the owner of a channel may do in it, besides speaking.
    OwnerPower {
        Mute = "mute",
        Deafen = "deafen",
        Move = "move",
        ManageChannel = "manageChannel",
        ManageMessages = "manageMessages",
    }
}

impl OwnerPower {
    pub const fn permission(self) -> u128 {
        match self {
            Self::Mute => MUTE_MEMBERS,
            Self::Deafen => DEAFEN_MEMBERS,
            Self::Move => MOVE_MEMBERS,
            Self::ManageChannel => MANAGE_CHANNELS,
            Self::ManageMessages => MANAGE_MESSAGES,
        }
    }

    /// Those a rule already there gives: what a transfer hands over.
    pub fn given_by(allowed: u128) -> Vec<Self> {
        let powers = Self::ALL.iter().copied();
        powers
            .filter(|power| allowed & power.permission() != 0)
            .collect()
    }
}

named! {
    /// Who writes in the chat of a new channel.
    #[derive(Default)]
    TextChat {
        /// The category decides.
        #[default]
        Inherited = "inherit",
        Open = "open",
        InVoice = "inVoice",
        Locked = "locked",
        Nobody = "nobody",
    }
}

impl TextChat {
    /// The mode the panel shows for it; `None` when the category decides.
    pub fn write_mode(self) -> Option<WriteMode> {
        match self {
            Self::Inherited => None,
            Self::Open => Some(WriteMode::Everyone),
            Self::InVoice => Some(WriteMode::InVoice),
            Self::Locked => Some(WriteMode::OwnerOnly),
            Self::Nobody => Some(WriteMode::Nobody),
        }
    }
}

#[derive(Clone)]
pub struct Policy {
    /// 0 for any number.
    pub seats: u32,
    /// Born locked: only the owner and the roles let in enter.
    pub is_locked: bool,
    pub roles_let_in: Vec<String>,
    pub text_chat: TextChat,
    pub owner_powers: Vec<OwnerPower>,
    pub visibility: Visibility,
    /// Whether members may save their settings and find them in their next channel.
    pub keeps_own_settings: bool,
}

impl Policy {
    /// The one `saved` describes, whatever is missing or wrong in it at its usual value.
    pub(super) fn of(saved: Option<&Value>, guild_id: &str) -> Self {
        let read = policy(saved, guild_id);
        let powers = read.rules.owner_powers.iter();
        Self {
            seats: u32::try_from(read.rules.user_limit).unwrap_or(0),
            is_locked: read.rules.lock_on_create,
            roles_let_in: read
                .rules
                .auto_allow_role_ids
                .iter()
                .map(ToString::to_string)
                .collect(),
            text_chat: TextChat::named(read.rules.text_chat).unwrap_or_default(),
            owner_powers: powers
                .filter_map(|power| OwnerPower::named(power))
                .collect(),
            visibility: Visibility::named(read.visibilite).unwrap_or_default(),
            keeps_own_settings: read.reglages_perso,
        }
    }

    /// That of a server that never set one.
    pub fn usual() -> Self {
        Self::of(None, "")
    }
}
