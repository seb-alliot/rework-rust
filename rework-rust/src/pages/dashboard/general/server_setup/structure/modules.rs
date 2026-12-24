//! The modules the layout can turn on.
use runique::prelude::*;

use super::{
    CHANNEL_HEALTH,
    bot_answers::{Answer, Planned},
};
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// What each element is plugged in: `st_wiring_…`.
pub(super) const WIRINGS: [&str; 14] = [
    "staff",
    "logs",
    "tickets",
    "leveling",
    "rpg",
    "tempvoice",
    "welcome",
    "rules",
    "member",
    "captcha",
    "honeypot",
    "starboard",
    "stats",
    "autothread",
];

pub(super) const MODULES: [(&str, &str, &str); 7] = [
    ("tickets", "st_module_tickets", "st_module_tickets_desc"),
    ("leveling", "st_module_leveling", "st_module_leveling_desc"),
    ("economy", "st_module_economy", "st_module_economy_desc"),
    (
        "nickname_moderation",
        "st_module_nickname_moderation",
        "st_module_nickname_moderation_desc",
    ),
    ("automod", "st_module_automod", "st_module_automod_desc"),
    (
        CHANNEL_HEALTH,
        "st_module_channel_health",
        "st_module_channel_health_desc",
    ),
    (
        "raid_protection",
        "st_verification_captcha",
        "st_verification_captcha_desc",
    ),
];

#[derive(Serialize)]
pub(super) struct Module {
    pub(super) key: String,
    pub(super) name: String,
    description: Option<String>,
    linked_to: Option<String>,
    link: Option<String>,
    /// It has nowhere to speak without its channel.
    may_be_muted: bool,
}

/// As the answer to the setup names them.
pub(super) fn names_by_module<'a>(
    modules: impl Iterator<Item = &'a Planned>,
) -> HashMap<&'a str, String> {
    modules
        .filter_map(|item| Some((item.module_id.as_deref()?, item.module_name())))
        .collect()
}

impl Module {
    pub(super) fn of(item: &Planned, answer: &Answer) -> Self {
        let channel = item
            .linked_to
            .as_deref()
            .and_then(|key| answer.plan.iter().find(|item| item.key == key));
        Self {
            key: item.key.clone(),
            name: item.module_name(),
            description: item
                .module_texts()
                .map(|(_, description)| text(description)),
            linked_to: item.linked_to.clone(),
            link: channel.map(|channel| {
                let channel = format!("#{}", channel.name);
                text_with("st_module_linked", &[("channel", &channel)])
            }),
            may_be_muted: item.module_id.as_deref() == Some(CHANNEL_HEALTH)
                && !answer.has_log_channel,
        }
    }
}
