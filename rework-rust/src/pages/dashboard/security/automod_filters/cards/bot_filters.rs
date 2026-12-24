//! The filters of the bot.
use super::{Offered, Tab, hate_symbols::hate, single_field_row, spam_filter::spam};
use page_settings_cards::{
    Card, Config, Field, Label, Labels, Row, choice, fields, lowercase_lines, note, number,
    shown_when, whole_number_in,
};
use pages_core::dashboard::shared::writing::translated_texts::text;

const LINK_ACTIONS: Labels = &[
    ("DELETE_AND_WARN", "am_action_delete_warn"),
    ("DELETE_ONLY", "am_action_delete_silent"),
    ("CENSOR", "am_action_censor"),
];

const GHOST_ACTIONS: Labels = &[
    ("ALERT", "am_ghostping_action_alert"),
    ("WARN", "am_ghostping_action_warn"),
];

const EVERYONE_ACTIONS: Labels = &[
    ("DELETE_ONLY", "am_everyone_delete_only"),
    ("DELETE_AND_WARN", "am_everyone_delete_warn"),
    ("TIMEOUT", "am_everyone_timeout"),
];

pub(super) const WORD_ACTIONS: Labels = &[
    ("BLOCK", "am_action_block"),
    ("TIMEOUT", "am_action_block_timeout"),
    ("ALERT", "am_action_alert_only"),
    ("CENSOR", "am_action_censor"),
];

pub(super) fn censor_hint(action: &'static str) -> Row {
    note(
        "am_action_censor_hint",
        "hint",
        shown_when(action, "CENSOR"),
    )
}

pub fn bot(config: &Config, offered: &Offered) -> Tab {
    let emojis = limited(
        config,
        "am_emojis_title",
        "smile",
        "emojisEnabled",
        "emojisLimit",
        "am_emojis_disabled",
    )
    .tested(simulated(offered, "emojis"));
    let mentions = limited(
        config,
        "am_mentions_title",
        "user",
        "mentionsEnabled",
        "mentionsLimit",
        "am_mentions_disabled",
    )
    .tested(simulated(offered, "mentions"));
    Tab::of(vec![
        vec![
            spam(config, offered),
            links(config, offered),
            hate(config),
            caps(config, offered),
        ],
        vec![emojis, mentions, ghost(config), everyone(config, offered)],
    ])
}

/// The address that tries a message against `rule`.
pub(super) fn simulated(offered: &Offered, rule: &str) -> String {
    format!("{}?rule={rule}", offered.simulator)
}

fn links(config: &Config, offered: &Offered) -> Card {
    Card::new(text("am_links_title"), "", "link", Vec::new())
        .switched(
            config,
            "linksEnabled",
            vec![
                single_field_row(choice(
                    config,
                    "linksAction",
                    "am_links_action_label",
                    LINK_ACTIONS,
                    "",
                )),
                censor_hint("linksAction"),
                single_field_row(Field::Range {
                    name: "linksLevel",
                    label: text("am_links_level_label"),
                    value: whole_number_in(config, "linksLevel").unwrap_or(1),
                    min: 0,
                    max: 2,
                    steps: vec![
                        text("am_links_level_0"),
                        text("am_links_level_1"),
                        text("am_links_level_2"),
                    ],
                    helps: vec![
                        Label {
                            text: text("am_links_level_0_hint"),
                            when: shown_when("linksLevel", "0"),
                        },
                        Label {
                            text: text("am_links_level_1_hint"),
                            when: shown_when("linksLevel", "1"),
                        },
                        Label {
                            text: text("am_links_level_2_hint"),
                            when: shown_when("linksLevel", "2"),
                        },
                    ],
                }),
                single_field_row(lowercase_lines(
                    config,
                    "linksWhitelist",
                    "am_links_whitelist_label",
                    "github.com\ngoogle.com",
                    "",
                )),
            ],
        )
        .tested(simulated(offered, "links"))
}

fn caps(config: &Config, offered: &Offered) -> Card {
    Card::new(text("am_caps_title"), "", "type", Vec::new())
        .switched(
            config,
            "capsEnabled",
            vec![fields(
                2,
                vec![
                    number(
                        config,
                        "capsThresholdPercent",
                        "am_caps_threshold",
                        20,
                        100,
                        "",
                    ),
                    number(config, "capsMinLength", "am_caps_minlength", 4, 1_000, ""),
                ],
            )],
        )
        .tested(simulated(offered, "caps"))
}

/// A limit per message. When it is off, a sentence says so.
fn limited(
    config: &Config,
    title: &str,
    icon: &'static str,
    name: &'static str,
    limit: &'static str,
    off: &str,
) -> Card {
    Card::new(
        text(title),
        "",
        icon,
        vec![note(off, "hint", shown_when(name, ""))],
    )
    .switched(
        config,
        name,
        vec![single_field_row(number(
            config,
            limit,
            "am_limit_per_message",
            1,
            1_000,
            "",
        ))],
    )
}

fn ghost(config: &Config) -> Card {
    Card::new(
        text("am_ghostping_title"),
        "am_ghostping_desc",
        "ghost",
        vec![note("am_ghostping_cache_warning", "warning", None)],
    )
    .switched(
        config,
        "ghostPingEnabled",
        vec![single_field_row(choice(
            config,
            "ghostPingAction",
            "am_sanction_label",
            GHOST_ACTIONS,
            "",
        ))],
    )
}

fn everyone(config: &Config, offered: &Offered) -> Card {
    Card::new(
        text("am_everyone_title"),
        "am_everyone_desc",
        "shield-alert",
        Vec::new(),
    )
    .switched(
        config,
        "antiEveryoneEnabled",
        vec![single_field_row(choice(
            config,
            "antiEveryoneAction",
            "am_sanction_label",
            EVERYONE_ACTIONS,
            "",
        ))],
    )
    .tested(simulated(offered, "everyone"))
}
