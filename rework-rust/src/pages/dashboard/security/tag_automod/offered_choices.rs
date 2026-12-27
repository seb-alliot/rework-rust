//! What the settings of the tags offer: channels, roles, waves and presets.
use runique::prelude::serde_json::Value;

use super::templates::{PRESET_CATEGORIES, Preset, WavePreset};
use crate::{labels::minutes_written, settings::WAVE_PRESETS};
use guild_automod::formulaires::TagAutomodSettings;
use page_settings_cards::Config;
use tools::{
    forms::form_choices::{Choice, SelectOption, with_missing_ids},
    writing::translated_texts::text,
};

fn number_of(config: &Config, name: &str) -> Option<i64> {
    config.get(name).and_then(Value::as_i64)
}

/// The channel of the alerts, and those it may move to.
pub(super) fn alert_channels(channels: Vec<Choice>, alert: Option<&str>) -> Vec<SelectOption> {
    let channels = with_missing_ids(channels, alert.into_iter(), "");
    let mut channel_picks = vec![SelectOption {
        value: String::new(),
        label: text("tam_alert_channel_ph"),
        picked: alert.is_none(),
    }];
    channel_picks.extend(channels.into_iter().map(|channel| SelectOption {
        picked: Some(channel.id.as_str()) == alert,
        value: channel.id,
        label: channel.name,
    }));
    channel_picks
}

pub(super) fn offered_roles(roles: Vec<Choice>) -> Vec<Choice> {
    roles
        .into_iter()
        .filter(|role| role.name != "@@everyone" && role.name != "@everyone")
        .map(|role| Choice {
            name: role.name.trim_start_matches('@').to_string(),
            id: role.id,
        })
        .collect()
}

pub(super) fn wave_presets(config: &Config) -> Vec<WavePreset> {
    let text_of = |name: &str| config.get(name).and_then(Value::as_str).unwrap_or_default();
    let mode = text_of("waveMode");
    let threshold = number_of(config, "waveThreshold");
    let window = number_of(config, "waveWindowSec");
    WAVE_PRESETS
        .into_iter()
        .map(|(value, label, detail, count, seconds)| WavePreset {
            label: text(label),
            detail,
            value,
            active: if mode == "ADAPTIVE" {
                text_of("wavePreset") == value
            } else {
                threshold == Some(i64::from(count)) && window == Some(i64::from(seconds))
            },
        })
        .collect()
}

pub(super) fn block_hours(config: &Config) -> Vec<SelectOption> {
    TagAutomodSettings::BLOCK_HOURS
        .into_iter()
        .map(|hours| SelectOption {
            value: hours.to_string(),
            label: if hours == 0 {
                text("tam_wave_block_none")
            } else {
                minutes_written(hours * 60)
            },
            picked: number_of(config, "waveBlockHours") == Some(hours),
        })
        .collect()
}

pub(super) fn presets(ticked: &[String]) -> Vec<Preset> {
    PRESET_CATEGORIES
        .into_iter()
        .map(|(value, label, tags)| Preset {
            value,
            label: text(label),
            tags,
            ticked: ticked.iter().any(|tick| tick == value),
        })
        .collect()
}
