//! The settings, as the menu of `components/security/antispam.html` shows them: a
//! screen by kind of spam, then the sanctions and who escapes them.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{Stats, TAB, tiers::Tiers};
use dashboard_frame::security::filter_tabs::filter_page;
use forms_settings_cards::{Kind, Setting, Written};
use page_settings_cards::{self as settings_cards, Chip, Config, chips, is_on};
use tools::{
    forms::form_choices::Choice,
    writing::translated_texts::{text, text_with},
};

/// Never reached: a score goes up to 100.
const HIGHEST_THRESHOLD: i64 = 101;

/// The thresholds, the lowest first: the setting, its tier, its texts.
pub(super) const THRESHOLDS: [(&str, &str, &str); 4] = [
    ("logThreshold", "log", "asp_tier_log"),
    ("deleteThreshold", "delete", "asp_tier_delete"),
    ("timeoutThreshold", "timeout", "asp_tier_timeout"),
    ("banThreshold", "ban", "asp_tier_ban"),
];

const SWITCHES: [&str; 10] = [
    "enabled",
    "shadowMode",
    "trustEnabled",
    "cadenceEnabled",
    "duplicateEnabled",
    "crossChannelEnabled",
    "typingSignalEnabled",
    "pasteSignalEnabled",
    "contentEnabled",
    "publicMessageEnabled",
];

/// With the least and the most each takes.
const NUMBERS: [(&str, i64, i64); 3] = [
    ("windowSeconds", 5, 300),
    ("crossChannelThreshold", 2, 20),
    ("timeoutMinutes", 1, 40320),
];

#[derive(Serialize)]
pub(super) struct Panel {
    address: String,
    /// The settings, under the names of the bot.
    config: Config,
    pub(super) may_manage: bool,
    channels: Vec<Choice>,
    roles: Vec<Chip>,
    places: Vec<Chip>,
    states: States,
    tiers: Tiers,
    public_footer: String,
    public_placeholder: String,
    /// The page of the filters of the bot.
    filters: String,
}

/// What the menu says of each screen.
#[derive(Serialize)]
struct States {
    general: String,
    messages: String,
    duplicates: String,
    crosschannel: String,
    automation: String,
    content: String,
    duration: String,
    public: String,
    review: String,
}

/// What the server offers to pick from.
pub(super) struct Offered {
    pub(super) channels: Vec<Choice>,
    pub(super) roles: Vec<Choice>,
    pub(super) places: Vec<Choice>,
}

/// What the bot takes when it has nothing saved.
pub(super) fn defaults() -> Config {
    let Value::Object(defaults) = json!({
        "enabled": false,
        "shadowMode": true,
        "logThreshold": 30,
        "deleteThreshold": 55,
        "timeoutThreshold": 75,
        "banThreshold": 95,
        "timeoutMinutes": 60,
        "alertChannelId": null,
        "publicMessageEnabled": false,
        "publicMessage": null,
        "bypassRoleIds": [],
        "bypassChannelIds": [],
        "typingSignalEnabled": true,
        "pasteSignalEnabled": true,
        "crossChannelEnabled": true,
        "duplicateEnabled": true,
        "cadenceEnabled": true,
        "contentEnabled": true,
        "trustEnabled": true,
        "windowSeconds": 30,
        "crossChannelThreshold": 3,
        "duplicateSimilarity": 0.85,
    }) else {
        unreachable!()
    };
    defaults
}

pub(super) fn whole_number_in(config: &Config, name: &str) -> i64 {
    settings_cards::whole_number_in(config, name).unwrap_or_default()
}

impl Panel {
    pub(super) fn of(
        guild_id: &str,
        config: Config,
        offered: Offered,
        stats: Option<&Stats>,
    ) -> Self {
        Self {
            address: filter_page(guild_id, TAB),
            may_manage: false,
            roles: chips(&config, "bypassRoleIds", &offered.roles),
            places: chips(&config, "bypassChannelIds", &offered.places),
            channels: offered.channels,
            states: States::of(&config, stats),
            tiers: Tiers::of(&config, stats),
            public_footer: text("asm_public_variables"),
            public_placeholder: text("asm_public_placeholder"),
            filters: filter_page(guild_id, ""),
            config,
        }
    }

    /// What its form may send.
    pub(super) fn settings(&self) -> Vec<Setting> {
        let ids = |chips: &[Chip]| {
            let ids = chips.iter().map(|chip| chip.id.clone());
            Kind::List(Some(ids.collect()))
        };
        let channels = self.channels.iter().map(|channel| channel.id.clone());
        let switches = SWITCHES.map(|name| (name, Kind::Switch));
        let numbers = NUMBERS.map(|(name, min, max)| (name, Kind::Whole { min, max }));
        let thresholds = THRESHOLDS.map(|(name, ..)| {
            let kind = Kind::Whole {
                min: 0,
                max: HIGHEST_THRESHOLD,
            };
            (name, kind)
        });
        let others = [
            ("duplicateSimilarity", Kind::Decimal { min: 0.5, max: 1.0 }),
            (
                "alertChannelId",
                Kind::Choice(channels.collect(), Written::OrNull),
            ),
            ("publicMessage", Kind::Text),
            ("bypassRoleIds", ids(&self.roles)),
            ("bypassChannelIds", ids(&self.places)),
        ];
        let settings = switches.into_iter().chain(numbers).chain(thresholds);
        settings
            .chain(others)
            .map(|(name, kind)| Setting {
                name: name.to_string(),
                kind,
            })
            .collect()
    }
}

impl States {
    fn of(config: &Config, stats: Option<&Stats>) -> Self {
        let while_any = |names: &[&str]| {
            let is_any_on = names.iter().any(|name| is_on(config, name));
            text(if is_any_on { "asm_on" } else { "asm_off" })
        };
        let minutes = whole_number_in(config, "timeoutMinutes").to_string();
        let waiting = stats.map_or(0, |stats| stats.pending_decision);
        Self {
            general: if is_on(config, "enabled") && is_on(config, "shadowMode") {
                text("asm_state_observation")
            } else {
                while_any(&["enabled"])
            },
            messages: while_any(&["cadenceEnabled"]),
            duplicates: while_any(&["duplicateEnabled"]),
            crosschannel: while_any(&["crossChannelEnabled"]),
            automation: while_any(&["typingSignalEnabled", "pasteSignalEnabled"]),
            content: while_any(&["contentEnabled"]),
            duration: text_with("asm_minutes", &[("count", &minutes)]),
            public: while_any(&["publicMessageEnabled"]),
            review: if waiting > 0 {
                waiting.to_string()
            } else {
                String::new()
            },
        }
    }
}
