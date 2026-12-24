//! The scams and the invites.
use super::Places;
use page_settings_cards::{
    Card, Config, Label, Labels, Row, chips, choice, fields, lines, number, single_choice_field,
    switch,
};
use pages_core::dashboard::shared::writing::translated_texts::text;

const SCAM_ACTIONS: Labels = &[
    ("DELETE", "common_delete"),
    ("DELETE_AND_WARN", "arx_scam_delete_warn"),
    ("DELETE_AND_TIMEOUT", "arx_scam_delete_timeout"),
    ("DELETE_AND_BAN", "arx_scam_delete_ban"),
];

pub fn scams(config: &Config, places: &Places) -> Vec<Card> {
    let channels = places.channels;
    vec![
        Card::new(
            text("arx_scam_title"),
            "arx_scam_desc",
            "fish",
            vec![
                switch(
                    config,
                    "scamFilterEnabled",
                    "arx_scam_title",
                    "arx_scam_switch_help",
                ),
                switch(
                    config,
                    "scamQrFilterEnabled",
                    "arx_qr_switch",
                    "arx_qr_switch_help",
                ),
                switch(
                    config,
                    "scamOcrEnabled",
                    "arx_ocr_switch",
                    "arx_ocr_switch_help",
                ),
                Row::Fields {
                    columns: 1,
                    boxed: true,
                    with_any: "scamQrFilterEnabled scamOcrEnabled",
                    when: None,
                    fields: vec![number(
                        config,
                        "scamQrTrustedMessages",
                        "arx_qr_trusted",
                        0,
                        10000,
                        "arx_qr_trusted_help",
                    )],
                },
                fields(
                    3,
                    vec![
                        choice(config, "scamFilterAction", "arx_action", SCAM_ACTIONS, ""),
                        number(
                            config,
                            "scamFilterTimeoutMin",
                            "arx_scam_timeout",
                            1,
                            40320,
                            "",
                        ),
                        single_choice_field(
                            config,
                            "scamFilterAlertChannelId",
                            "arx_alert_channel",
                            channels,
                            "",
                        ),
                    ],
                ),
                fields(
                    2,
                    vec![
                        lines(
                            config,
                            "scamFilterCustomDomains",
                            "arx_scam_extra_domains",
                            "arx_scam_extra_domains_ph",
                            "",
                        ),
                        lines(
                            config,
                            "scamFilterWhitelist",
                            "arx_scam_whitelist",
                            "arx_scam_whitelist_ph",
                            "",
                        ),
                    ],
                ),
            ],
        ),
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
                            channels,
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
            ],
        ),
    ]
}

pub fn invites(config: &Config, places: &Places) -> Vec<Card> {
    vec![Card::new(
        "Invite Guard".to_string(),
        "arx_invite_desc",
        "link",
        vec![
            switch(
                config,
                "inviteGuardEnabled",
                "Invite Guard",
                "arx_invite_guard_help",
            ),
            switch(
                config,
                "inviteRequireUnitary",
                "arx_invite_unitary",
                "arx_invite_unitary_help",
            ),
            switch(
                config,
                "inviteValidationEnabled",
                "arx_invite_validation",
                "arx_invite_validation_help",
            ),
            fields(
                3,
                vec![
                    number(
                        config,
                        "inviteSpamThreshold",
                        "arx_invite_threshold",
                        1,
                        100,
                        "arx_invite_threshold_help",
                    ),
                    number(
                        config,
                        "inviteSpamWindowSec",
                        "arx_window_seconds",
                        5,
                        3600,
                        "",
                    ),
                    single_choice_field(
                        config,
                        "inviteAlertChannelId",
                        "arx_alert_channel",
                        places.channels,
                        "",
                    ),
                ],
            ),
            Row::Chips {
                name: "inviteBypassRoleIds",
                labels: vec![Label {
                    text: text("arx_invite_bypass_roles"),
                    when: None,
                }],
                chips: chips(config, "inviteBypassRoleIds", places.roles),
                warning: None,
                when: None,
            },
        ],
    )]
}
