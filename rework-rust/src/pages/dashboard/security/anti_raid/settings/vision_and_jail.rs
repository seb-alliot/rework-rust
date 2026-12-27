//! The images looked at, and the jail.
use super::Places;
use page_settings_cards::{
    Card, Config, Field, Label, Labels, Pick, Row, choice, fields, label_of, setting_text,
    shown_when, single_choice_field, switch, ticks,
};
use tools::writing::translated_texts::text;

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

const CLEANED_UP_AFTER: Labels = &[
    ("BAN", "arx_cleanup_t_ban"),
    ("TEMP_BAN", "arx_cleanup_t_temp_ban"),
    ("SOFTBAN", "arx_cleanup_t_softban"),
    ("KICK", "arx_cleanup_t_kick"),
    ("JAIL", "arx_cleanup_t_jail"),
    ("TIMEOUT", "arx_cleanup_t_timeout"),
];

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
        *shown = shown_when("visionSanction", "TIMEOUT BAN JAIL");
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
                single_choice_field(
                    config,
                    "visionReviewChannelId",
                    "arx_vision_review_channel",
                    places.channels,
                    "arx_vision_review_help",
                ),
            ],
        ),
    ];
    if setting_text(config, "jailRoleId").is_empty() {
        rows.push(Row::Callout {
            text: text("arx_vision_no_jail"),
            level: "warning",
            when: shown_when("visionSanction", "JAIL"),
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
                shown_when(sanction, "BAN JAIL")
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
    if setting_text(config, "jailRoleId").is_empty() {
        rows.push(Row::Callout {
            text: text("arx_jail_create_hint"),
            level: "info",
            when: None,
        });
    }
    rows.push(fields(
        2,
        vec![
            single_choice_field(
                config,
                "jailRoleId",
                "arx_jail_role",
                places.roles,
                "arx_jail_role_help",
            ),
            single_choice_field(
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
    rows.push(switch(
        config,
        "jailNicknameLock",
        "arx_jail_nick_lock",
        "arx_jail_nick_lock_help",
    ));
    Card::new(text("arx_jail_title"), "arx_jail_desc", "lock", rows)
}

/// What a sanction takes away with the member.
pub fn cleanup(config: &Config) -> Card {
    Card::new(
        text("arx_cleanup_title"),
        "arx_cleanup_desc",
        "trash",
        vec![
            Row::Chips {
                name: "sanctionCleanupTypes",
                labels: vec![Label {
                    text: text("arx_cleanup_types"),
                    when: None,
                }],
                chips: ticks(config, "sanctionCleanupTypes", CLEANED_UP_AFTER),
                help: String::new(),
                warning: None,
                when: None,
            },
            switch(
                config,
                "sanctionCleanupMessages",
                "arx_cleanup_messages",
                "arx_cleanup_messages_help",
            ),
            switch(
                config,
                "sanctionCleanupInvites",
                "arx_cleanup_invites",
                "arx_cleanup_invites_help",
            ),
        ],
    )
}
