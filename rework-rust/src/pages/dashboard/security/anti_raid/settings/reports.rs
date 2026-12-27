//! What the members report, and what is made of those who abuse it.
use super::Places;
use page_settings_cards::{
    Card, Config, Field, Labels, choice, fields, number, shown_when, single_choice_field, switch,
};
use tools::writing::translated_texts::text;

const GROUPINGS: Labels = &[
    ("OFF", "rsg_grouping_off"),
    ("TARGET", "rsg_grouping_target"),
    ("WINDOW", "rsg_grouping_window"),
];

/// What the one who reported is told.
const REPORTER_TOLD: Labels = &[
    ("OFF", "rsg_notify_off"),
    ("HANDLED", "rsg_notify_handled"),
    ("VERDICT", "rsg_notify_verdict"),
    ("DETAILED", "rsg_notify_detailed"),
];

const ABUSE_ACTIONS: Labels = &[
    ("OFF", "rsg_abuse_off"),
    ("FLAG", "rsg_abuse_flag"),
    ("BLOCK", "rsg_abuse_block"),
    ("WARN", "rsg_abuse_warn"),
    ("TIMEOUT", "rsg_abuse_timeout"),
];

pub(super) fn reports(config: &Config, places: &Places) -> Card {
    let shown_for = |mut field: Field, name, is| {
        if let Field::Number { when, .. } = &mut field {
            *when = shown_when(name, is);
        }
        field
    };
    let abuse = |name, label, max| {
        let field = number(config, name, label, 1, max, "");
        shown_for(field, "reportsAbuseAction", "FLAG BLOCK WARN TIMEOUT")
    };
    let role = |name, label, help| single_choice_field(config, name, label, places.roles, help);
    Card::new(
        text("arx_reports_title"),
        "arx_reports_desc",
        "flag",
        vec![
            switch(
                config,
                "reportsEnabled",
                "arx_reports_switch",
                "arx_reports_help",
            ),
            switch(
                config,
                "reportsAnonymous",
                "arx_reports_anonymous",
                "arx_reports_anonymous_help",
            ),
            fields(
                2,
                vec![
                    single_choice_field(
                        config,
                        "reportsChannelId",
                        "arx_reports_channel",
                        places.channels,
                        "",
                    ),
                    number(
                        config,
                        "reportsCooldownSec",
                        "arx_reports_cooldown",
                        0,
                        3600,
                        "arx_reports_cooldown_help",
                    ),
                ],
            ),
            switch(config, "reportsThreads", "rsg_threads", "rsg_threads_help"),
            fields(
                2,
                vec![
                    choice(config, "reportsGrouping", "rsg_grouping", GROUPINGS, ""),
                    shown_for(
                        number(
                            config,
                            "reportsGroupingWindowH",
                            "rsg_grouping_window_h",
                            1,
                            720,
                            "",
                        ),
                        "reportsGrouping",
                        "WINDOW",
                    ),
                    choice(
                        config,
                        "reportsNotifyReporter",
                        "rsg_notify",
                        REPORTER_TOLD,
                        "",
                    ),
                ],
            ),
            fields(
                2,
                vec![
                    role(
                        "reportsTrustedRoleId",
                        "rsg_trusted_role",
                        "rsg_trusted_role_help",
                    ),
                    role("reportsModRoleId", "rsg_mod_role", "rsg_mod_role_help"),
                ],
            ),
            fields(
                3,
                vec![
                    choice(config, "reportsAbuseAction", "rsg_abuse", ABUSE_ACTIONS, ""),
                    abuse("reportsAbuseThreshold", "rsg_abuse_threshold", 50),
                    abuse("reportsAbuseWindowDays", "rsg_abuse_window", 365),
                ],
            ),
        ],
    )
}
