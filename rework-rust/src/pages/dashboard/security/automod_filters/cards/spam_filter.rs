//! The filter of the spam, and the slowmodes it may set.
use super::{Offered, bot_filters::simulated, single_field_row};
use page_settings_cards::{Card, Config, Labels, Row, choice, fields, number, shown_when, switch};
use pages_core::dashboard::shared::writing::translated_texts::text;

const SPAM_ACTIONS: Labels = &[
    ("WARN", "am_action_warn"),
    ("TIMEOUT", "am_action_timeout_10"),
];

/// The settings of the slowmode set on a group that spams, then of the one set
/// ahead of a busy channel; each hidden while it is off.
fn slowmode_rows(config: &Config) -> (Row, Row) {
    let mut group = fields(
        2,
        vec![
            number(
                config,
                "spamGroupSlowmodeSeconds",
                "am_spam_group_slowmode",
                1,
                21_600,
                "",
            ),
            number(
                config,
                "spamGroupSlowmodeMinutes",
                "am_spam_group_duration",
                1,
                1_440,
                "",
            ),
        ],
    );
    let mut preventive = fields(
        2,
        vec![
            number(
                config,
                "preventiveSlowmodeMsgThreshold",
                "amx_slowmode_msgs",
                3,
                200,
                "",
            ),
            number(
                config,
                "preventiveSlowmodeMinUsers",
                "amx_slowmode_users",
                2,
                50,
                "",
            ),
            number(
                config,
                "preventiveSlowmodeWindowSec",
                "amx_slowmode_window",
                2,
                120,
                "",
            ),
            number(
                config,
                "preventiveSlowmodeSeconds",
                "amx_slowmode_seconds",
                1,
                21_600,
                "",
            ),
            number(
                config,
                "preventiveSlowmodeMinutes",
                "amx_slowmode_minutes",
                1,
                1_440,
                "",
            ),
        ],
    );
    for (row, switch_name) in [
        (&mut group, "spamGroupSlowmodeEnabled"),
        (&mut preventive, "preventiveSlowmodeEnabled"),
    ] {
        if let Row::Fields { when: shown, .. } = row {
            *shown = shown_when(switch_name, "on");
        }
    }
    (group, preventive)
}

pub(super) fn spam(config: &Config, offered: &Offered) -> Card {
    let (group, preventive) = slowmode_rows(config);
    Card::new(text("am_spam_title"), "", "clock", Vec::new())
        .switched(
            config,
            "spamEnabled",
            vec![
                fields(
                    2,
                    vec![
                        number(config, "spamLimit", "am_spam_max_messages", 2, 20, ""),
                        number(config, "spamIntervalSeconds", "am_spam_interval", 1, 30, ""),
                    ],
                ),
                single_field_row(choice(
                    config,
                    "spamAction",
                    "am_spam_action_label",
                    SPAM_ACTIONS,
                    "",
                )),
                switch(
                    config,
                    "spamGroupSlowmodeEnabled",
                    "am_spam_group_title",
                    "am_spam_group_desc",
                ),
                group,
                switch(
                    config,
                    "preventiveSlowmodeEnabled",
                    "amx_slowmode",
                    "amx_slowmode_desc",
                ),
                preventive,
            ],
        )
        .tested(simulated(offered, "spam"))
}
