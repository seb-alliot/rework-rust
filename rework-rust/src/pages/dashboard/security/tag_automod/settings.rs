//! What the buttons of the page write at once: its templates and the presets of a wave.
use runique::prelude::*;

use entities_protection::tag_automod_config::ActiveModel;
use guild_automod::formulaires::tag_sanctions::MILDEST_ACTION;

const JAIL: &str = "JAIL";

/// The wave presets: their label, what they say, then the arrivals and the seconds
/// they count.
pub const WAVE_PRESETS: [(&str, &str, &str, i32, i32); 3] = [
    ("SOFT", "tam_preset_soft", "8 / 1 min", 8, 60),
    ("NORMAL", "tam_preset_normal", "5 / 2 min", 5, 120),
    ("STRICT", "tam_preset_strict", "3 / 5 min", 3, 300),
];

/// Settings written at once, and their names for the journal.
pub type Known = (ActiveModel, &'static str);

/// What the templates that save at once write.
pub fn template_settings(template: &str) -> Option<Known> {
    let mut row = ActiveModel {
        enabled: Set(true),
        ..Default::default()
    };
    let written = match template {
        "wave" => {
            row.wave_enabled = Set(true);
            row.wave_mode = Set("ADAPTIVE".to_string());
            row.wave_preset = Set("NORMAL".to_string());
            row.wave_action = Set(JAIL.to_string());
            row.wave_block_hours = Set(24);
            row.wave_report_fleet = Set(true);
            "enabled, waveEnabled, waveMode, wavePreset, waveAction, waveBlockHours, waveReportFleet"
        }
        "shared" => {
            row.shared_list_enabled = Set(true);
            row.shared_list_action = Set(JAIL.to_string());
            "enabled, sharedListEnabled, sharedListAction"
        }
        "mine" => {
            row.impersonation_enabled = Set(true);
            row.impersonation_action = Set(JAIL.to_string());
            "enabled, impersonationEnabled, impersonationAction"
        }
        "young" => {
            row.new_account_enabled = Set(true);
            row.new_account_days = Set(7);
            row.new_account_action = Set(MILDEST_ACTION.to_string());
            "enabled, newAccountEnabled, newAccountDays, newAccountAction"
        }
        _ => return None,
    };
    Some((row, written))
}

pub fn wave_preset_settings(preset: &str) -> Option<Known> {
    let (name, _, _, count, seconds) = WAVE_PRESETS
        .into_iter()
        .find(|(name, ..)| *name == preset)?;
    let row = ActiveModel {
        wave_preset: Set(name.to_string()),
        wave_threshold: Set(count),
        wave_window_sec: Set(seconds),
        ..Default::default()
    };
    Some((row, "wavePreset, waveThreshold, waveWindowSec"))
}
