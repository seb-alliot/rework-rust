//! What the bot answers about the birthdays.
use runique::prelude::*;

use tools::writing::translated_texts::{number, text, text_with};

/// `/birthdays`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) config: Settings,
    /// `None` without a role, or when the bot can't tell.
    pub(super) role_manageable: Option<bool>,
    pub(super) total: i64,
    pub(super) member_count: Option<i64>,
    pub(super) stats: Stats,
    pub(super) upcoming: Vec<Upcoming>,
    pub(super) gift_items: Vec<GiftItem>,
}

/// Read as the bot writes them; the template takes them by their Rust names.
#[derive(Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub(super) struct Settings {
    pub(super) channel_id: Option<String>,
    pub(super) role_id: Option<String>,
    message: Option<String>,
    pub(super) extra_messages: Vec<String>,
    group_message: Option<String>,
    pub(super) announce_hour: u32,
    embed_enabled: bool,
    pub(super) embed_color: Option<String>,
    image_url: Option<String>,
    pub(super) wish_button: bool,
    pub(super) dm_enabled: bool,
    dm_message: Option<String>,
    pub(super) reminder_channel_id: Option<String>,
    pub(super) calendar_channel_id: Option<String>,
    gift_coins: i64,
    gift_xp: i64,
    #[serde(default)]
    gift_xp_boost: f64,
    pub(super) gift_role_id: Option<String>,
    pub(super) gift_item_id: Option<String>,
    member_gifts: bool,
}

#[derive(Deserialize)]
pub(super) struct Stats {
    pub(super) signups: Vec<Signups>,
    pub(super) visible: i64,
}

#[derive(Deserialize)]
pub(super) struct Signups {
    /// `2026-12`.
    pub(super) month: String,
    pub(super) count: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Upcoming {
    pub(super) user_id: String,
    pub(super) day: u32,
    pub(super) month: u32,
    pub(super) in_days: i64,
    pub(super) display_name: Option<String>,
    pub(super) avatar_url: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct GiftItem {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) emoji: Option<String>,
}

impl Settings {
    pub(super) fn gift(&self) -> String {
        if self.gift_coins == 0 && self.gift_xp == 0 {
            return text("bdy_gift_none");
        }
        text_with(
            "bdy_gift_summary",
            &[
                ("coins", &number(self.gift_coins)),
                ("xp", &number(self.gift_xp)),
            ],
        )
    }
}
