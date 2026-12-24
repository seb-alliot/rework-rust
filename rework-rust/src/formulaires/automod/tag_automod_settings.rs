//! `PATCH /api/dashboard/guilds/{guild_id}/tag-automod`: how the server tags
//! are watched (`guild::automod::tag_automod::settings::configure`).
use runique::prelude::{serde_json::json, *};

use super::tag_sanctions::{LONGEST_TAG, MOST_SANCTION_MINUTES, action_in};
use crate::{
    common::sent_values::length,
    entities::tag_automod_config,
    formulaires::shared::{
        ids_in, leave_labels_to_page, once_each, sent_in_camel_case, texts_in, texts_kept_in,
    },
};

/// The roles, and the members, a server can exempt.
const MOST_EXEMPTED: usize = 100;
/// The tags a server can take out of Kotbo's lists.
const MOST_EXCLUDED: usize = 100;

/// The lists of tags Kotbo keeps, by what they stand for.
const CATEGORIES: [&str; 4] = ["HATE", "ANTISEMITISM", "EXTREMISM", "POLITICS"];
const WAVE_MODES: [&str; 2] = ["ADAPTIVE", "FIXED"];
const WAVE_PRESETS: [&str; 3] = ["SOFT", "NORMAL", "STRICT"];
const NEW_ACCOUNT_SCOPES: [&str; 2] = ["ANY", "UNKNOWN"];

const ACTIONS: [&str; 7] = [
    "allowlist_action",
    "shared_list_action",
    "preset_action",
    "wave_action",
    "new_account_action",
    "mass_adopt_action",
    "impersonation_action",
];
/// Each number and its limits.
const NUMBERS: [(&str, i32, i32); 12] = [
    // How long each sanction lasts; left empty, the bot decides.
    ("allowlist_duration_min", 1, MOST_SANCTION_MINUTES),
    ("shared_list_duration_min", 1, MOST_SANCTION_MINUTES),
    ("preset_duration_min", 1, MOST_SANCTION_MINUTES),
    ("wave_duration_min", 1, MOST_SANCTION_MINUTES),
    ("new_account_duration_min", 1, MOST_SANCTION_MINUTES),
    ("impersonation_duration_min", 1, MOST_SANCTION_MINUTES),
    ("wave_threshold", 2, 100),
    ("wave_window_sec", 10, 3600),
    ("wave_block_hours", 0, 24 * 30),
    ("new_account_days", 1, 365),
    ("mass_adopt_threshold", 2, 100),
    ("mass_adopt_window_min", 1, 24 * 60),
];

#[form(
    schema = tag_automod_config,
    fields = [
        enabled, test_mode, on_join, on_tag_change, exempt_role_ids, exempt_user_ids,
        alert_channel_id, allowlist_only, allowlist_action, allowlist_duration_min,
        shared_list_enabled, shared_list_action, shared_list_duration_min, preset_categories,
        preset_action, preset_duration_min, preset_excluded, wave_enabled, wave_mode,
        wave_preset, wave_threshold, wave_window_sec, wave_action, wave_duration_min,
        wave_block_hours, wave_report_fleet, new_account_enabled, new_account_days,
        new_account_scope, new_account_action, new_account_duration_min, mass_adopt_enabled,
        mass_adopt_threshold, mass_adopt_window_min, mass_adopt_action, impersonation_enabled,
        impersonation_action, impersonation_duration_min
    ]
)]
pub struct TagAutomodSettings;

impl TagAutomodSettings {
    pub const NAME: &'static str = "tag_automod";
}

#[async_trait]
impl RuniqueForm for TagAutomodSettings {
    /// What is left empty stays as it is.
    fn customize(form: &mut Forms) {
        let choices = ["wave_mode", "wave_preset", "new_account_scope"];
        for name in ACTIONS.into_iter().chain(choices) {
            form.field_required(name, false);
        }
        for (name, ..) in NUMBERS {
            form.field_required(name, false);
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    /// A number is brought back within its limits, a word the setting doesn't
    /// know leaves it as it is.
    async fn clean_field(&mut self, name: &str) -> bool {
        let limits = NUMBERS.into_iter().find(|(number, ..)| *number == name);
        if let Some((_, least, most)) = limits
            && let Some(number) = self.cleaned::<i32>(name)
        {
            self.add_value(name, &number.clamp(least, most).to_string());
            return true;
        }
        let sent = self.form.fields()[name].value();
        let kept = match name {
            _ if sent.is_empty() => return true,
            _ if ACTIONS.contains(&name) => action_in(sent).to_string(),
            "wave_mode" if !WAVE_MODES.contains(&sent) => String::new(),
            "wave_preset" if !WAVE_PRESETS.contains(&sent) => String::new(),
            "new_account_scope" if !NEW_ACCOUNT_SCOPES.contains(&sent) => String::new(),
            "exempt_role_ids" | "exempt_user_ids" => json!(ids_in(sent, MOST_EXEMPTED)).to_string(),
            "preset_categories" => {
                let categories = texts_kept_in(sent, |category| CATEGORIES.contains(&category));
                json!(categories.unwrap_or_default()).to_string()
            }
            "preset_excluded" => {
                // As Discord shows them: in capitals.
                let tags = texts_in(sent)
                    .into_iter()
                    .map(|tag| tag.trim().to_uppercase())
                    .filter(|tag| !tag.is_empty() && length(tag) <= LONGEST_TAG);
                let mut tags = once_each(tags);
                tags.truncate(MOST_EXCLUDED);
                json!(tags).to_string()
            }
            _ => return true,
        };
        self.add_value(name, &kept);
        true
    }
}
