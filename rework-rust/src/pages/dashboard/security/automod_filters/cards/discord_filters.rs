//! The filters of Discord.
use super::{
    Offered, Tab,
    bot_filters::{WORD_ACTIONS, censor_hint},
    single_field_row, timeout,
};
use page_settings_cards::{Card, Config, Row, Tick, choice, is_on, lines, lowercase_lines};
use tools::writing::translated_texts::text;

/// The rules Kotbo writes in Discord's own AutoMod.
pub fn discord(config: &Config, offered: &Offered) -> Tab {
    Tab::of(vec![
        vec![words(config, offered)],
        vec![profanity(config)],
        vec![invites(config)],
    ])
}

fn words(config: &Config, offered: &Offered) -> Card {
    Card::new(
        text("am_customwords_title"),
        "am_customwords_desc",
        "filter",
        Vec::new(),
    )
    .switched(
        config,
        "customWordsEnabled",
        vec![
            single_field_row(choice(
                config,
                "customWordsAction",
                "am_action_label",
                WORD_ACTIONS,
                "",
            )),
            censor_hint("customWordsAction"),
            timeout(config, "customWordsTimeoutSec", "customWordsAction"),
            single_field_row(lowercase_lines(
                config,
                "customWords",
                "am_customwords_list_label",
                "am_ph_words_example",
                "am_customwords_wildcard_hint",
            )),
            single_field_row(lowercase_lines(
                config,
                "customWordsAllowList",
                "am_customwords_allow_label",
                "",
                "",
            )),
        ],
    )
    .tested(format!("{}?rule=keywords", offered.simulator))
}

fn profanity(config: &Config) -> Card {
    Card::new(
        text("am_profanity_title"),
        "am_profanity_desc",
        "shield-x",
        Vec::new(),
    )
    .switched(
        config,
        "profanityEnabled",
        vec![
            Row::Boxes {
                title: text("am_profanity_categories"),
                help: String::new(),
                unlisted: "",
                boxes: [
                    ("profanityPresetProfanity", "am_profanity_cat_insults"),
                    ("profanityPresetSexual", "am_profanity_cat_sexual"),
                    ("profanityPresetSlurs", "am_profanity_cat_slurs"),
                ]
                .into_iter()
                .map(|(name, label)| Tick {
                    name: name.to_string(),
                    label: text(label),
                    help: text(&format!("{label}_desc")),
                    is_on: is_on(config, name),
                })
                .collect(),
                when: None,
            },
            single_field_row(choice(
                config,
                "profanityAction",
                "am_action_label",
                WORD_ACTIONS,
                "",
            )),
            censor_hint("profanityAction"),
            timeout(config, "profanityTimeoutSec", "profanityAction"),
            single_field_row(lowercase_lines(
                config,
                "profanityAllowList",
                "am_profanity_allow_label",
                "am_ph_profanity_allow_example",
                "",
            )),
        ],
    )
}

fn invites(config: &Config) -> Card {
    Card::new(
        text("am_invitefilter_title"),
        "am_invitefilter_desc",
        "user-plus",
        Vec::new(),
    )
    .switched(
        config,
        "inviteFilterEnabled",
        vec![
            single_field_row(choice(
                config,
                "inviteFilterAction",
                "am_action_label",
                WORD_ACTIONS,
                "",
            )),
            censor_hint("inviteFilterAction"),
            timeout(config, "inviteFilterTimeoutSec", "inviteFilterAction"),
            single_field_row(lines(
                config,
                "inviteFilterAllowedGuilds",
                "am_invitefilter_allowed_label",
                "am_ph_invite_codes_example",
                "am_invitefilter_allowed_hint",
            )),
        ],
    )
}
