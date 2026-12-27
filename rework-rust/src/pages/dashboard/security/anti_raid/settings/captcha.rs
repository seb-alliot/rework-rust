//! The captcha asked of who arrives.
use runique::prelude::serde_json::Value;

use super::Places;
use page_settings_cards::{
    Card, Config, Field, Label, Labels, Row, captcha_reminder_days, choice, fields, is_on, number,
    open_messages_warning, shown_when, single_choice_field, switch, whole_number_in,
};
use tools::writing::translated_texts::text;

const CAPTCHA_MODES: Labels = &[
    ("IMAGE", "cap_mode_image"),
    ("KEYPAD", "cap_mode_keypad"),
    ("VOICE", "cap_mode_voice"),
];

const VOICE_LOCALES: Labels = &[("FR", "cap_lang_fr"), ("EN", "cap_lang_en")];

const FAIL_ACTIONS: Labels = &[("KICK", "arx_age_action_kick"), ("BAN", "cap_ban")];

const CAPTCHA_TRIGGERS: Labels = &[
    ("ALWAYS", "arx_captcha_always"),
    ("AUTO", "arx_captcha_auto"),
    ("SMART", "arx_captcha_smart"),
];

/// `CaptchaFields.svelte`, then the trigger and the server's icon.
pub fn captcha(config: &Config, places: &Places) -> Vec<Card> {
    let days = config.get("captchaReminderDays").and_then(Value::as_array);
    let days = days.into_iter().flatten().filter_map(Value::as_i64);
    let days: Vec<i64> = days.collect();
    let mut rows = vec![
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
        places_of(config, places),
        voice(config, places),
        fields(
            3,
            vec![
                number(config, "captchaTimeoutMinutes", "cap_timeout", 1, 1440, ""),
                number(config, "captchaMaxAttempts", "cap_attempts", 1, 10, ""),
                choice(config, "captchaFailAction", "cap_fail", FAIL_ACTIONS, ""),
            ],
        ),
    ];
    if !is_on(config, "dmLockEnabled") {
        let timeout = whole_number_in(config, "captchaTimeoutMinutes");
        rows.push(open_messages_warning(timeout.unwrap_or_default()));
    }
    rows.push(captcha_reminder_days(&days));
    rows.push(fields(2, vec![trigger(config)]));
    rows.push(server_icon(config));
    vec![Card::new(
        text("arx_captcha_title"),
        "arx_captcha_desc",
        "user-check",
        rows,
    )]
}

fn trigger(config: &Config) -> Field {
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
                when: shown_when("captchaTrigger", "ALWAYS"),
            },
            Label {
                text: text("arx_captcha_auto_help"),
                when: shown_when("captchaTrigger", "AUTO"),
            },
            Label {
                text: text("arx_captcha_smart_help"),
                when: shown_when("captchaTrigger", "SMART"),
            },
        ];
    }
    trigger
}

/// On unless it was turned off.
fn server_icon(config: &Config) -> Row {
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
    icon
}

/// Its channels and its roles.
fn places_of(config: &Config, places: &Places) -> Row {
    fields(
        2,
        vec![
            single_choice_field(
                config,
                "captchaChannelId",
                "arx_vision_review_channel",
                places.channels,
                "",
            ),
            single_choice_field(
                config,
                "captchaUnverifiedRoleId",
                "cap_unverified_role",
                places.roles,
                "cap_unverified_help",
            ),
            single_choice_field(
                config,
                "captchaVerifiedRoleId",
                "cap_verified_role",
                places.roles,
                "cap_verified_help",
            ),
            single_choice_field(
                config,
                "captchaLogChannelId",
                "cap_log_channel",
                places.channels,
                "",
            ),
        ],
    )
}

fn voice(config: &Config, places: &Places) -> Row {
    Row::Fields {
        columns: 3,
        boxed: true,
        with_any: "",
        when: shown_when("captchaMode", "VOICE"),
        fields: vec![
            single_choice_field(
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
    }
}
