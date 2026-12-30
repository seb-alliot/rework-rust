//! The icons of the panel. The picture of the state names its own the same way.
use base_discord::server_content::emojis::Emojis;
use guild_temp_voice::{rights::Visibility, writing::WriteMode};

pub const BAN: &str = "ktb_ban";
pub const CHECK: &str = "ktb_check";
pub const CROSS: &str = "ktb_cross";
pub const CROWN: &str = "ktb_crown";
pub const DOT: &str = "ktb_dot";
pub const KICK: &str = "ktb_kick";
pub const LOCK: &str = "ktb_lock";
pub const MESSAGE: &str = "ktb_msg";
pub const MUTE: &str = "ktb_mute";
pub const PROFILE: &str = "ktb_profile";
pub const SETTINGS: &str = "ktb_settings";
pub const SHIELD: &str = "ktb_shield";
pub const UNLOCK: &str = "ktb_unlock";
pub const VOICE: &str = "ktb_voice";
pub const WARNING: &str = "ktb_warn";

/// The bot has none of its own for these.
pub const CLAIM: &str = "🙋";
pub const BACK: &str = "◀️";

/// How Discord shows them.
pub struct Icons(Emojis);

impl Icons {
    pub async fn read() -> Self {
        Self(Emojis::of_discord().await)
    }

    /// One of the bot's, as a message writes it.
    pub fn draw(&self, icon: &str) -> String {
        self.0.draw(&format!(":{icon}:"))
    }

    /// The icon, then the text.
    pub fn before(&self, icon: &str, text: &str) -> String {
        format!("{} {text}", self.draw(icon))
    }
}

pub const fn of_lock(is_locked: bool) -> &'static str {
    if is_locked { LOCK } else { UNLOCK }
}

pub const fn of_visibility(visibility: Visibility) -> &'static str {
    match visibility {
        Visibility::All => UNLOCK,
        Visibility::FollowsAccess => SHIELD,
        Visibility::Private => LOCK,
    }
}

/// That of the state: the menu shows a globe for everyone.
pub const fn of_mode(mode: WriteMode) -> &'static str {
    match mode {
        WriteMode::Everyone => MESSAGE,
        WriteMode::InVoice => VOICE,
        WriteMode::OwnerOnly => CROWN,
        WriteMode::Nobody => MUTE,
    }
}
