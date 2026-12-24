//! The parts of the settings: what is watched, the tiers, the signals and who escapes.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::Stats;
use page_settings_cards::{
    self as settings_cards, Card, Config, Field, Row, chips, fields, number, shown_when,
    single_choice_field, switch,
};
use pages_core::dashboard::shared::{
    forms::form_choices,
    writing::translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub(super) struct Slider {
    pub(super) name: &'static str,
    pub(super) tier: &'static str,
    pub(super) label: String,
    pub(super) help: String,
    pub(super) value: i64,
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

/// The thresholds, the lowest first: the setting, its tier, its texts.
pub(super) const THRESHOLDS: [(&str, &str, &str); 4] = [
    ("logThreshold", "log", "asp_tier_log"),
    ("deleteThreshold", "delete", "asp_tier_delete"),
    ("timeoutThreshold", "timeout", "asp_tier_timeout"),
    ("banThreshold", "ban", "asp_tier_ban"),
];

/// The switches of the signals, with the signal that tells how much each did.
const SIGNALS: [(&str, &str, &str); 7] = [
    ("typingSignalEnabled", "asp_toggle_typing", "no_typing"),
    ("pasteSignalEnabled", "asp_toggle_paste", "paste_burst"),
    (
        "crossChannelEnabled",
        "asp_toggle_cross_channel",
        "cross_channel_burst",
    ),
    ("duplicateEnabled", "asp_toggle_duplicate", "near_duplicate"),
    ("cadenceEnabled", "asp_toggle_cadence", "inhuman_rate"),
    ("contentEnabled", "asp_toggle_content", "mention_burst"),
    ("trustEnabled", "asp_toggle_trust", ""),
];

pub(super) fn whole_number_in(config: &Config, name: &str) -> i64 {
    settings_cards::whole_number_in(config, name).unwrap_or_default()
}

pub(super) fn activation(config: &Config, channels: &[form_choices::Choice]) -> Card {
    let mut alert =
        single_choice_field(config, "alertChannelId", "asp_alert_channel", channels, "");
    if let Field::Choice { options, .. } = &mut alert
        && let Some(first) = options.first_mut()
    {
        first.label = text("asp_alert_channel_default");
    }
    let shadow_off = format!(
        "{}{}",
        text("asp_shadow_off_label"),
        text("asp_shadow_off_desc")
    );
    Card::new(
        text("asp_activation_title"),
        "asp_activation_desc",
        "power",
        vec![
            switch(config, "enabled", "asp_engine", "asp_engine_desc"),
            switch(config, "shadowMode", "asp_shadow_mode", ""),
            Row::Note {
                text: text("asp_shadow_on"),
                level: "hint",
                when: shown_when("shadowMode", "on"),
            },
            Row::Note {
                text: shadow_off,
                level: "warning",
                when: shown_when("shadowMode", ""),
            },
            fields(
                2,
                vec![
                    alert,
                    number(
                        config,
                        "timeoutMinutes",
                        "asp_timeout_minutes",
                        1,
                        40320,
                        "",
                    ),
                ],
            ),
        ],
    )
}

pub(super) fn signals(config: &Config, stats: Option<&Stats>) -> Card {
    let mut rows: Vec<Row> = SIGNALS
        .into_iter()
        .map(|(name, label, signal)| {
            let mut row = switch(config, name, label, &format!("{label}_help"));
            let used = stats.and_then(|stats| {
                stats
                    .signals
                    .iter()
                    .find(|used| !signal.is_empty() && used.kind == signal)
            });
            if let (Row::Switch { badge, .. }, Some(used)) = (&mut row, used) {
                *badge = text_with(
                    "asp_signal_usage",
                    &[
                        ("count", &used.count.to_string()),
                        ("weight", &format!("{:.2}", used.weight)),
                    ],
                );
            }
            row
        })
        .collect();
    let similarity = config.get("duplicateSimilarity").and_then(Value::as_f64);
    rows.push(fields(
        3,
        vec![
            number(config, "windowSeconds", "asp_window_seconds", 5, 300, ""),
            number(
                config,
                "crossChannelThreshold",
                "asp_cross_channel_threshold",
                2,
                20,
                "",
            ),
            Field::Decimal {
                name: "duplicateSimilarity",
                label: text("asp_duplicate_similarity"),
                value: similarity,
                min: 0.5,
                max: 1.0,
                step: 0.01,
                help: String::new(),
            },
        ],
    ));
    Card::new(text("asp_signals_title"), "asp_signals_desc", "radar", rows)
}

pub(super) fn exemptions(
    config: &Config,
    places: &[form_choices::Choice],
    roles: &[form_choices::Choice],
) -> Card {
    let title = |label: &str, name: &str| {
        let ticked = settings_cards::listed(config, name).len();
        let label = text(label);
        if ticked > 0 {
            format!("{label} ({ticked})")
        } else {
            label
        }
    };
    let chips_of = |name: &'static str, label: &str, list: &[form_choices::Choice]| Row::Chips {
        name,
        labels: vec![settings_cards::Label {
            text: title(label, name),
            when: None,
        }],
        chips: chips(config, name, list),
        warning: None,
        when: None,
    };
    Card::new(
        text("asp_exemptions_title"),
        "asp_exemptions_desc",
        "lock",
        vec![
            chips_of("bypassRoleIds", "asp_exempt_roles", roles),
            chips_of("bypassChannelIds", "asp_exempt_channels", places),
            Row::Note {
                text: text("asp_exempt_channels_help"),
                level: "hint",
                when: None,
            },
        ],
    )
}
