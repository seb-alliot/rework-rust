//! The cards of settings of each tab, saved together by the form of the tab.
use crate::pages::dashboard::security::settings_cards::{
    Card, Config, Field, Label, Labels, Pick, Row, chips, choice, fields, label_of, lines, message,
    note, number, place, switch, when, written,
};
use crate::pages::dashboard::shared::{form_choices::Choice, translated_texts::text};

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
const CAPTCHA_MODES: Labels = &[("IMAGE", "cap_mode_image"), ("VOICE", "cap_mode_voice")];
const VOICE_LOCALES: Labels = &[("FR", "cap_lang_fr"), ("EN", "cap_lang_en")];
const FAIL_ACTIONS: Labels = &[("KICK", "arx_age_action_kick"), ("BAN", "cap_ban")];
const CAPTCHA_TRIGGERS: Labels = &[
    ("ALWAYS", "arx_captcha_always"),
    ("AUTO", "arx_captcha_auto"),
    ("SMART", "arx_captcha_smart"),
];
const SCAM_ACTIONS: Labels = &[
    ("DELETE", "common_delete"),
    ("DELETE_AND_WARN", "arx_scam_delete_warn"),
    ("DELETE_AND_TIMEOUT", "arx_scam_delete_timeout"),
    ("DELETE_AND_BAN", "arx_scam_delete_ban"),
];
pub const VISION_SANCTIONS: Labels = &[
    ("DELETE", "arx_sanction_delete_only"),
    ("WARN", "arx_sanction_warn"),
    ("TIMEOUT", "Timeout"),
    ("JAIL", "arx_jail_title"),
    ("KICK", "arx_sanction_kick"),
    ("SOFTBAN", "Softban"),
    ("BAN", "arx_sanction_ban"),
];
/// The empty one is « permanent », offered for a ban or the jail only.
pub const VISION_DURATIONS: Labels = &[
    ("5", "5 minutes"),
    ("60", "arx_duration_1h"),
    ("1440", "arx_duration_1d"),
    ("10080", "arx_duration_7d"),
    ("43200", "arx_duration_30d"),
    ("", "arx_duration_permanent"),
];

/// The channels and roles the fields offer.
pub struct Places<'a> {
    pub channels: &'a [Choice],
    pub voice_channels: &'a [Choice],
    pub roles: &'a [Choice],
}

pub fn detection(config: &Config, places: &Places) -> Vec<Card> {
    let channels = places.channels;
    let jail_hint = if written(config, "jailRoleId").is_empty() {
        format!(
            "{} {}",
            text("arx_age_jail_hint"),
            text("arx_age_jail_no_role")
        )
    } else {
        text("arx_age_jail_hint")
    };
    vec![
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
                        place(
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
        ),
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
                    when: when("accountAgeAction", "JAIL"),
                },
                note(
                    "arx_age_ban_warning",
                    "danger",
                    when("accountAgeAction", "BAN"),
                ),
                fields(
                    2,
                    vec![
                        place(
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
        ),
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
                            when: when("rolePersistMode", "LIST"),
                        },
                        Label {
                            text: text("arx_persist_never"),
                            when: when("rolePersistMode", "ALL"),
                        },
                    ],
                    chips: chips(config, "rolePersistRoleIds", places.roles),
                    warning: Some(Label {
                        text: text("arx_persist_empty_warning"),
                        when: when("rolePersistMode", "LIST"),
                    }),
                    when: None,
                },
            ],
        ),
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
        ),
    ]
}

/// `CaptchaFields.svelte`, then the trigger and the server's icon.
pub fn captcha(config: &Config, places: &Places) -> Vec<Card> {
    let mut trigger = choice(
        config,
        "captchaTrigger",
        "arx_captcha_trigger",
        CAPTCHA_TRIGGERS,
        "",
    );
    if let Field::Choice { helps, .. } = &mut trigger {
        *helps = vec![
            Label {
                text: text("arx_captcha_always_help"),
                when: when("captchaTrigger", "ALWAYS"),
            },
            Label {
                text: text("arx_captcha_auto_help"),
                when: when("captchaTrigger", "AUTO"),
            },
            Label {
                text: text("arx_captcha_smart_help"),
                when: when("captchaTrigger", "SMART"),
            },
        ];
    }
    let mut icon = switch(
        config,
        "captchaUseServerIcon",
        "arx_captcha_branding",
        "arx_captcha_branding_help",
    );
    if let Row::Switch { on, .. } = &mut icon {
        *on = config
            .get("captchaUseServerIcon")
            .and_then(|value| value.as_bool())
            != Some(false);
    }
    vec![Card::new(
        text("arx_captcha_title"),
        "arx_captcha_desc",
        "user-check",
        vec![
            switch(config, "captchaEnabled", "cap_title", "cap_desc"),
            fields(
                1,
                vec![choice(
                    config,
                    "captchaMode",
                    "sff_mode",
                    CAPTCHA_MODES,
                    "cap_voice_hint",
                )],
            ),
            fields(
                2,
                vec![
                    place(
                        config,
                        "captchaChannelId",
                        "arx_vision_review_channel",
                        places.channels,
                        "",
                    ),
                    place(
                        config,
                        "captchaUnverifiedRoleId",
                        "cap_unverified_role",
                        places.roles,
                        "cap_unverified_help",
                    ),
                    place(
                        config,
                        "captchaVerifiedRoleId",
                        "cap_verified_role",
                        places.roles,
                        "cap_verified_help",
                    ),
                    place(
                        config,
                        "captchaLogChannelId",
                        "cap_log_channel",
                        places.channels,
                        "",
                    ),
                ],
            ),
            Row::Fields {
                columns: 3,
                boxed: true,
                with_any: "",
                when: when("captchaMode", "VOICE"),
                fields: vec![
                    place(
                        config,
                        "captchaVoiceChannelId",
                        "cap_voice_channel",
                        places.voice_channels,
                        "",
                    ),
                    choice(
                        config,
                        "captchaVoiceLocale",
                        "cap_voice_lang",
                        VOICE_LOCALES,
                        "",
                    ),
                    number(
                        config,
                        "captchaVoiceQueueLimit",
                        "cap_queue",
                        1,
                        200,
                        "cap_queue_help",
                    ),
                ],
            },
            fields(
                3,
                vec![
                    number(config, "captchaTimeoutMinutes", "cap_timeout", 1, 120, ""),
                    number(config, "captchaMaxAttempts", "cap_attempts", 1, 10, ""),
                    choice(config, "captchaFailAction", "cap_fail", FAIL_ACTIONS, ""),
                ],
            ),
            fields(2, vec![trigger]),
            icon,
        ],
    )]
}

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
                        place(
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
                        place(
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
                    place(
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

/// The settings of Kotbo Vision; its lists and images are `vision.rs`.
pub fn vision(config: &Config, places: &Places) -> Vec<Card> {
    let mut duration = choice(
        config,
        "visionDurationMin",
        "arx_vision_duration",
        VISION_DURATIONS,
        "",
    );
    if let Field::Choice {
        options,
        sent,
        when: shown,
        ..
    } = &mut duration
    {
        let saved = config
            .get("visionDurationMin")
            .and_then(|value| value.as_i64())
            .map(|minutes| minutes.to_string())
            .unwrap_or_default();
        *options = durations(&saved, "visionSanction");
        *sent = "number";
        *shown = when("visionSanction", "TIMEOUT BAN JAIL");
    }
    let mut rows = vec![
        switch(config, "visionEnabled", "Kotbo Vision", "arx_vision_help"),
        fields(
            3,
            vec![
                choice(
                    config,
                    "visionSanction",
                    "arx_vision_sanction",
                    VISION_SANCTIONS,
                    "",
                ),
                duration,
                place(
                    config,
                    "visionReviewChannelId",
                    "arx_vision_review_channel",
                    places.channels,
                    "arx_vision_review_help",
                ),
            ],
        ),
    ];
    if written(config, "jailRoleId").is_empty() {
        rows.push(Row::Callout {
            text: text("arx_vision_no_jail"),
            level: "warning",
            when: when("visionSanction", "JAIL"),
        });
    }
    rows.push(switch(
        config,
        "visionNotifyMember",
        "arx_vision_notify",
        "arx_vision_notify_help",
    ));
    rows.push(switch(
        config,
        "visionUncertainDelete",
        "arx_vision_uncertain_delete",
        "arx_vision_uncertain_delete_help",
    ));
    vec![Card::new(
        "Kotbo Vision".to_string(),
        "arx_vision_desc",
        "image-off",
        rows,
    )]
}

/// The durations of a sanction of Vision: « permanent » only while `sanction`
/// is a ban or the jail. A saved one that isn't offered stays picked.
pub fn durations(saved: &str, sanction: &'static str) -> Vec<Pick> {
    let mut options: Vec<Pick> = VISION_DURATIONS
        .iter()
        .map(|(value, label)| Pick {
            value: value.to_string(),
            label: label_of(label),
            picked: *value == saved,
            when: if value.is_empty() {
                when(sanction, "BAN JAIL")
            } else {
                None
            },
        })
        .collect();
    if !options.iter().any(|option| option.picked) {
        options.insert(
            0,
            Pick {
                label: format!("{saved} minutes"),
                value: saved.to_string(),
                picked: true,
                when: None,
            },
        );
    }
    options
}

pub fn jail(config: &Config, places: &Places) -> Card {
    let mut rows = Vec::new();
    if written(config, "jailRoleId").is_empty() {
        rows.push(Row::Callout {
            text: text("arx_jail_create_hint"),
            level: "info",
            when: None,
        });
    }
    rows.push(fields(
        2,
        vec![
            place(
                config,
                "jailRoleId",
                "arx_jail_role",
                places.roles,
                "arx_jail_role_help",
            ),
            place(
                config,
                "jailChannelId",
                "arx_jail_channel",
                places.channels,
                "arx_jail_channel_help",
            ),
        ],
    ));
    rows.push(switch(
        config,
        "jailStripRoles",
        "arx_jail_strip",
        "arx_jail_strip_help",
    ));
    rows.push(switch(
        config,
        "discordQuarantineSyncEnabled",
        "arx_jail_discord_sync",
        "arx_jail_discord_sync_help",
    ));
    Card::new(text("arx_jail_title"), "arx_jail_desc", "lock", rows)
}
