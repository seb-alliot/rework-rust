//! `POST /dashboard/{guild_id}/security/filters/tags/settings/{part}`: how the server
//! tags are watched, each part as it changes. Saved by
//! `guild::automod::tag_automod::settings::save_sent`.
use runique::prelude::{serde_json::json, *};

use super::tag_sanctions::{
    ACTIONS, LONGEST_TAG, MOST_SANCTION_MINUTES, choice_field, is_for_detections, lasts, minutes,
    tags_in,
};
use base::common::{web::sent_values::length, writing::format::is_discord_id};
use entities_protection::tag_automod_config;
use form_shared::{
    leave_labels_to_page, once_each, sent_in_camel_case,
    settings_parts::{ON, field_text, ids_sent, is_saved, save_only, several_ids, toggle},
};

/// The roles a server can exempt.
const MOST_EXEMPTED: usize = 100;
/// The tags a server can take out of Kotbo's lists.
const MOST_EXCLUDED: usize = 100;

/// The lists of tags Kotbo keeps, by what they stand for.
const CATEGORIES: [&str; 4] = ["HATE", "ANTISEMITISM", "EXTREMISM", "POLITICS"];
/// The lists followed when none is picked.
const USUAL_CATEGORIES: &str = "HATE,ANTISEMITISM,EXTREMISM";
const FIXED: &str = "FIXED";
const WAVE_MODES: [&str; 2] = ["ADAPTIVE", FIXED];
const NEW_ACCOUNT_SCOPES: [&str; 2] = ["ANY", "UNKNOWN"];

const ALERT_CHANNEL: &str = "alert_channel_id";
const EXEMPT_ROLES: &str = "exempt_role_ids";
const WAVE_BLOCK: &str = "wave_block_hours";
const PRESET_CATEGORIES: &str = "preset_categories";
const PRESET_EXCLUDED: &str = "preset_excluded";
/// The ends of `wave_duration_min`, the length of `wave_action`.
const DURATION: &str = "_duration_min";
const ACTION: &str = "_action";

const SWITCHES: [&str; 11] = [
    "enabled",
    "test_mode",
    "on_join",
    "on_tag_change",
    "allowlist_only",
    "shared_list_enabled",
    "wave_enabled",
    "wave_report_fleet",
    "new_account_enabled",
    "mass_adopt_enabled",
    "impersonation_enabled",
];
const DETECTION_ACTIONS: [&str; 7] = [
    "allowlist_action",
    "shared_list_action",
    "preset_action",
    "wave_action",
    "new_account_action",
    "mass_adopt_action",
    "impersonation_action",
];
/// How long each sanction lasts; left empty, the bot decides.
const DURATIONS: [&str; 6] = [
    "allowlist_duration_min",
    "shared_list_duration_min",
    "preset_duration_min",
    "wave_duration_min",
    "new_account_duration_min",
    "impersonation_duration_min",
];
/// Each number and its limits.
const NUMBERS: [(&str, i64, i64); 6] = [
    ("wave_threshold", 2, 100),
    ("wave_window_sec", 10, 3600),
    (WAVE_BLOCK, 0, 30 * 24),
    ("new_account_days", 1, 365),
    ("mass_adopt_threshold", 2, 100),
    ("mass_adopt_window_min", 1, 24 * 60),
];

/// In the order the journal lists them.
#[form(
    schema = tag_automod_config,
    fields = [
        enabled, test_mode, on_join, on_tag_change, exempt_role_ids, alert_channel_id,
        allowlist_only, allowlist_action, allowlist_duration_min, shared_list_enabled,
        shared_list_action, shared_list_duration_min, preset_categories, preset_action,
        preset_duration_min, preset_excluded, wave_enabled, wave_mode, wave_threshold,
        wave_window_sec, wave_action, wave_duration_min, wave_block_hours, wave_report_fleet,
        new_account_enabled, new_account_days, new_account_scope, new_account_action,
        new_account_duration_min, mass_adopt_enabled, mass_adopt_threshold,
        mass_adopt_window_min, mass_adopt_action, impersonation_enabled, impersonation_action,
        impersonation_duration_min
    ]
)]
pub struct TagAutomodSettings;

impl TagAutomodSettings {
    pub const NAME: &'static str = "tag_automod";

    /// How long a wave can block its tag, in hours: what the page offers.
    pub const BLOCK_HOURS: [i64; 5] = [0, 6, 24, 72, 168];

    /// Keeps the settings of the part `part` of the page; `false` when there is no such
    /// part. A detection turned off only sends its switch. `follows_lists`: the switch
    /// that shows Kotbo's lists, which no column holds.
    pub fn keep_part(&mut self, part: &str, follows_lists: bool) -> bool {
        let Some(mut columns) = self.columns_of(part, follows_lists) else {
            return false;
        };
        columns.retain(|name| self.is_given(name));
        save_only::<Self>(self.forms_mut(), |name| columns.contains(&name));
        if follows_lists && field_text(self.forms(), PRESET_CATEGORIES).is_empty() {
            self.add_value(PRESET_CATEGORIES, USUAL_CATEGORIES);
        }
        true
    }

    fn columns_of(&self, part: &str, follows_lists: bool) -> Option<Vec<&'static str>> {
        let detection = |switch: &'static str, body: &[&'static str]| {
            let mut columns = vec![switch];
            if field_text(self.forms(), switch) == ON {
                columns.extend(body);
            }
            columns
        };
        Some(match part {
            "state" => vec!["enabled", "test_mode"],
            "watched" => vec!["on_join", "on_tag_change", ALERT_CHANNEL, EXEMPT_ROLES],
            "wave" => detection(
                "wave_enabled",
                &[
                    "wave_action",
                    "wave_duration_min",
                    "wave_mode",
                    "wave_threshold",
                    "wave_window_sec",
                    WAVE_BLOCK,
                    "wave_report_fleet",
                ],
            ),
            "adoption" => detection(
                "mass_adopt_enabled",
                &[
                    "mass_adopt_action",
                    "mass_adopt_threshold",
                    "mass_adopt_window_min",
                ],
            ),
            "new-accounts" => detection(
                "new_account_enabled",
                &[
                    "new_account_action",
                    "new_account_duration_min",
                    "new_account_days",
                    "new_account_scope",
                ],
            ),
            "impersonation" => detection(
                "impersonation_enabled",
                &["impersonation_action", "impersonation_duration_min"],
            ),
            "shared-list" => detection(
                "shared_list_enabled",
                &["shared_list_action", "shared_list_duration_min"],
            ),
            "allowlist" => detection(
                "allowlist_only",
                &["allowlist_action", "allowlist_duration_min"],
            ),
            // None is followed once its switch is off.
            "kept-lists" if follows_lists => vec![
                PRESET_CATEGORIES,
                "preset_action",
                "preset_duration_min",
                PRESET_EXCLUDED,
            ],
            "kept-lists" => vec![PRESET_CATEGORIES],
            _ => return None,
        })
    }

    /// Whether what was sent for `name` changes it. A sanction that doesn't last keeps
    /// its length, an adaptive wave its numbers; a number left empty stays too.
    fn is_given(&self, name: &str) -> bool {
        let sent = |name: &str| field_text(self.forms(), name);
        if let Some(sanction) = name.strip_suffix(DURATION) {
            return lasts(sent(&format!("{sanction}{ACTION}")));
        }
        match name {
            "wave_threshold" | "wave_window_sec" if sent("wave_mode") != FIXED => false,
            ALERT_CHANNEL => sent(name).is_empty() || is_discord_id(sent(name)),
            _ if NUMBERS.iter().any(|(number, ..)| *number == name) => !sent(name).is_empty(),
            _ => true,
        }
    }
}

#[async_trait]
impl RuniqueForm for TagAutomodSettings {
    fn customize(form: &mut Forms) {
        for name in SWITCHES {
            toggle(form, name);
        }
        for name in DETECTION_ACTIONS {
            let offered = ACTIONS
                .into_iter()
                .filter(|action| is_for_detections(action));
            form.field(&choice_field(name, offered));
        }
        for name in DURATIONS {
            form.field(&minutes(name));
        }
        for (name, least, most) in NUMBERS {
            form.field(
                &NumericField::integer(name)
                    .min_i64(least, "")
                    .max_i64(most, ""),
            );
        }
        form.field(&choice_field("wave_mode", WAVE_MODES));
        form.field(&choice_field("new_account_scope", NEW_ACCOUNT_SCOPES));
        several_ids(form, EXEMPT_ROLES);
        several_ids(form, PRESET_CATEGORIES);
        form.field(&TextField::plaintext(PRESET_EXCLUDED));
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    /// What a list can't hold is left out of it.
    async fn clean_field(&mut self, name: &str) -> bool {
        if !is_saved(self.forms(), name) {
            // A list that isn't saved must still read as one: empty does.
            if [EXEMPT_ROLES, PRESET_CATEGORIES, PRESET_EXCLUDED].contains(&name) {
                self.add_value(name, "");
            }
            return true;
        }
        let list = match name {
            EXEMPT_ROLES => {
                let ids = ids_sent(self.forms(), name).into_iter();
                let mut ids = once_each(ids.filter(|id| is_discord_id(id)));
                ids.truncate(MOST_EXEMPTED);
                ids
            }
            PRESET_CATEGORIES => {
                let categories = ids_sent(self.forms(), name).into_iter();
                once_each(categories.filter(|category| CATEGORIES.contains(&category.as_str())))
            }
            PRESET_EXCLUDED => {
                let mut tags = tags_in(field_text(self.forms(), name));
                tags.retain(|tag| length(tag) <= LONGEST_TAG);
                tags.truncate(MOST_EXCLUDED);
                tags
            }
            _ => {
                if DURATIONS.contains(&name)
                    && let Some(minutes) = self.cleaned::<i32>(name)
                {
                    let minutes = Ord::min(minutes, MOST_SANCTION_MINUTES);
                    self.add_value(name, &minutes.to_string());
                }
                return true;
            }
        };
        self.add_value(name, &json!(list).to_string());
        true
    }
}
