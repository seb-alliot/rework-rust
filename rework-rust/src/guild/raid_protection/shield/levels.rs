//! The five levels of Shield, from 5, all is well, to 1, the disaster.
use runique::translation::Lang;

use entities_protection::raid_protection_config::Model;
use guild_moderation::bot_texts::said;

/// From the calmest.
pub const ALL: [Level; 5] = [Level(5), Level(4), Level(3), Level(2), Level(1)];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Level(i32);

/// All is well.
impl Default for Level {
    fn default() -> Self {
        Self(5)
    }
}

impl Level {
    /// The one of the server; all is well when what is saved makes no sense.
    pub fn of(settings: &Model) -> Self {
        Self::numbered(settings.shield_level).unwrap_or_default()
    }

    pub fn numbered(number: i32) -> Option<Self> {
        (1..=5).contains(&number).then_some(Self(number))
    }

    pub fn number(self) -> i32 {
        self.0
    }

    pub fn emoji(self) -> &'static str {
        match self.0 {
            5 => "🔵",
            4 => "🟢",
            3 => "🟡",
            2 => "🔴",
            _ => "⚪",
        }
    }

    pub fn color(self) -> u32 {
        match self.0 {
            5 => 0x3b_82_f6,
            4 => 0x22_c5_5e,
            3 => 0xea_b3_08,
            2 => 0xef_44_44,
            _ => 0xf5_f5_f5,
        }
    }

    pub fn name(self, lang: Lang) -> String {
        said(lang, &format!("x8_shield_l{}_name", self.0), &[])
    }

    pub fn summary(self, lang: Lang) -> String {
        said(lang, &format!("x8_shield_l{}_summary", self.0), &[])
    }
}

/// Whether the captcha has all it needs: it can be off all the same.
pub fn has_captcha(settings: &Model) -> bool {
    let is_chosen = |id: &Option<String>| id.as_deref().is_some_and(|id| !id.is_empty());
    is_chosen(&settings.captcha_channel_id) && is_chosen(&settings.captcha_unverified_role_id)
}
