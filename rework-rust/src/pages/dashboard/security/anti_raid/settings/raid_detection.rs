//! How a raid is seen, and what is done then.
use super::Places;
use page_settings_cards::{
    Card, Config, Label, Labels, Row, chips, choice, fields, lines, message, note, number,
    setting_text, shown_when, single_choice_field, switch,
};
use tools::writing::translated_texts::text;

const RAID_ACTIONS: Labels = &[
    ("LOCK", "arx_action_lock"),
    ("CAPTCHA", "arx_action_captcha"),
    ("KICK", "arx_action_kick"),
];

const AGE_UNITS: Labels = &[("DAYS", "arx_unit_days"), ("MONTHS", "arx_unit_months")];

const AGE_ACTIONS: Labels = &[
    ("ALERT", "arx_age_action_alert"),
    ("KICK", "arx_age_action_kick"),
    ("JAIL", "arx_age_action_jail"),
    ("TEMPBAN", "arx_age_action_tempban"),
    ("BAN", "arx_age_action_ban"),
];

const PERSIST_MODES: Labels = &[
    ("ALL", "arx_persist_mode_all"),
    ("LIST", "arx_persist_mode_list"),
];

pub fn detection(config: &Config, places: &Places) -> Vec<Card> {
    vec![
        burst(config, places),
        account_age(config, places),
        kept_roles(config, places),
        join_lock(config),
    ]
}

/// What counts as a raid, and what is done then.
fn burst(config: &Config, places: &Places) -> Card {
    let channels = places.channels;
    Card::new(
        text("arx_detection_title"),
        "arx_detection_desc",
        "shield-alert",
        vec![
            switch(
                config,
                "antiRaidEnabled",
                "nav_security_antiraid",
                "arx_antiraid_help",
            ),
            fields(
                2,
                vec![
                    number(
                        config,
                        "antiRaidJoinThreshold",
                        "arx_join_threshold",
                        2,
                        200,
                        "arx_join_threshold_help",
                    ),
                    number(
                        config,
                        "antiRaidJoinWindowSec",
                        "arx_window_seconds",
                        5,
                        600,
                        "arx_join_window_help",
                    ),
                ],
            ),
            fields(
                1,
                vec![choice(
                    config,
                    "antiRaidAction",
                    "arx_trigger_action",
                    RAID_ACTIONS,
                    "arx_action_kick_warning",
                )],
            ),
            fields(
                2,
                vec![
                    single_choice_field(
                        config,
                        "antiRaidAlertChannelId",
                        "arx_alert_channel",
                        channels,
                        "arx_alert_channel_help",
                    ),
                    number(
                        config,
                        "antiRaidAutoDisableMinutes",
                        "arx_auto_disable",
                        1,
                        1440,
                        "arx_auto_disable_help",
                    ),
                ],
            ),
        ],
    )
}

/// The accounts too young to come in.
fn account_age(config: &Config, places: &Places) -> Card {
    let channels = places.channels;
    let jail_hint = if setting_text(config, "jailRoleId").is_empty() {
        format!(
            "{} {}",
            text("arx_age_jail_hint"),
            text("arx_age_jail_no_role")
        )
    } else {
        text("arx_age_jail_hint")
    };
    Card::new(
        text("arx_age_title"),
        "arx_age_desc",
        "user-x",
        vec![
            switch(
                config,
                "accountAgeGuardEnabled",
                "arx_age_switch",
                "arx_age_switch_help",
            ),
            fields(
                3,
                vec![
                    // Its most, 120 months or 3650 days, follows the unit (`anti_raid.js`).
                    number(config, "accountAgeMinValue", "arx_age_min", 1, 3650, ""),
                    choice(config, "accountAgeMinUnit", "arx_unit", AGE_UNITS, ""),
                    choice(config, "accountAgeAction", "arx_action", AGE_ACTIONS, ""),
                ],
            ),
            // Shown by `anti_raid.js` while the age asked is a year or more.
            Row::Note {
                text: text("arx_age_threshold_warning"),
                level: "age_warning",
                when: None,
            },
            Row::Note {
                text: jail_hint,
                level: "hint",
                when: shown_when("accountAgeAction", "JAIL"),
            },
            note(
                "arx_age_ban_warning",
                "danger",
                shown_when("accountAgeAction", "BAN"),
            ),
            fields(
                2,
                vec![
                    single_choice_field(
                        config,
                        "accountAgeAlertChannelId",
                        "arx_alert_channel",
                        channels,
                        "arx_age_alert_help",
                    ),
                    message(
                        config,
                        "accountAgeMessage",
                        "arx_dm_message",
                        "arx_dm_message_help",
                    ),
                ],
            ),
            fields(
                1,
                vec![lines(
                    config,
                    "accountAgeWhitelist",
                    "arx_age_whitelist",
                    "123456789012345678",
                    "arx_age_whitelist_help",
                )],
            ),
        ],
    )
}

/// The roles given back to who comes back.
fn kept_roles(config: &Config, places: &Places) -> Card {
    Card::new(
        text("arx_persist_title"),
        "arx_persist_desc",
        "user-plus",
        vec![
            switch(
                config,
                "rolePersistEnabled",
                "arx_persist_switch",
                "arx_persist_switch_help",
            ),
            switch(
                config,
                "rolePersistStaff",
                "arx_persist_staff",
                "arx_persist_staff_help",
            ),
            fields(
                2,
                vec![
                    choice(
                        config,
                        "rolePersistMode",
                        "arx_persist_mode",
                        PERSIST_MODES,
                        "",
                    ),
                    number(
                        config,
                        "rolePersistMaxDays",
                        "arx_persist_days",
                        1,
                        365,
                        "arx_persist_days_help",
                    ),
                ],
            ),
            Row::Chips {
                name: "rolePersistRoleIds",
                labels: vec![
                    Label {
                        text: text("arx_persist_restored"),
                        when: shown_when("rolePersistMode", "LIST"),
                    },
                    Label {
                        text: text("arx_persist_never"),
                        when: shown_when("rolePersistMode", "ALL"),
                    },
                ],
                chips: chips(config, "rolePersistRoleIds", places.roles),
                help: String::new(),
                warning: Some(Label {
                    text: text("arx_persist_empty_warning"),
                    when: shown_when("rolePersistMode", "LIST"),
                }),
                when: None,
            },
        ],
    )
}

/// The door closed to everyone.
fn join_lock(config: &Config) -> Card {
    Card::new(
        text("arx_join_lock"),
        "arx_join_lock_desc",
        "lock",
        vec![
            switch(
                config,
                "joinLockKick",
                "arx_join_lock_kick",
                "arx_join_lock_kick_help",
            ),
            fields(
                1,
                vec![message(config, "joinLockMessage", "arx_dm_message", "")],
            ),
        ],
    )
}
