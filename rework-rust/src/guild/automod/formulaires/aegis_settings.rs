//! `POST /dashboard/{guild_id}/security/aegis?sub=…`: the settings of Aegis, those of
//! the tab that is open. Saved by `guild::automod::aegis::save_sent`. One wrong value
//! refuses the whole.
use runique::{
    prelude::{serde_json::json, *},
    translation::{t, tf},
};

use base_writing::format::is_discord_id;
use entities_protection::aegis_config;
use form_shared::{
    leave_labels_to_page, once_each, refuse_saying, sent_in_camel_case,
    settings_parts::{field_text, ids_sent, is_saved, save_only, toggle},
};

const AUTO_ACTION: &str = "auto_action";
const HARASSMENT_ACTION: &str = "harassment_action";
const WARN_WEIGHT: &str = "warn_weight";
const TIMEOUT: &str = "timeout_minutes";

const REVIEW_CHANNEL: &str = "review_channel_id";
const DISTRESS_CHANNEL: &str = "distress_channel_id";
const EXEMPT_CHANNELS: &str = "exempt_channel_ids";
const EXEMPT_ROLES: &str = "exempt_role_ids";

/// What the settings of the tab `modules` start with.
const MODULES: [&str; 3] = ["conflict_", "harassment_", "distress_"];

const SWITCHES: [&str; 15] = [
    "notify_member",
    "analyze_toxicity",
    "analyze_emotions",
    "analyze_topics",
    "analyze_messages",
    "analyze_threads",
    "analyze_voice_chats",
    "analyze_exempt",
    "analyze_edits",
    "analyze_nicknames",
    "analyze_tickets",
    "ticket_priority_boost",
    "conflict_enabled",
    "harassment_enabled",
    "distress_enabled",
];

const DELETE_AND_WARN: &str = "DELETE_AND_WARN";
const DELETE_AND_TIMEOUT: &str = "DELETE_AND_TIMEOUT";
pub(crate) const AUTO_ACTIONS: [&str; 3] = ["DELETE", DELETE_AND_WARN, DELETE_AND_TIMEOUT];
pub(crate) const HARASSMENT_ACTIONS: [&str; 2] = ["ALERT", "TIMEOUT"];
pub(crate) const MOST_EXEMPTED: usize = 100;

/// Each number, its limits and the key of its name.
pub(crate) const NUMBERS: [(&str, i32, i32, &str); 14] = [
    (
        AegisSettings::REVIEW_THRESHOLD,
        50,
        99,
        "api.aegis_review_threshold",
    ),
    (
        AegisSettings::AUTO_THRESHOLD,
        50,
        100,
        "api.aegis_auto_threshold",
    ),
    (WARN_WEIGHT, 0, 3, "api.aegis_warn_weight"),
    (TIMEOUT, 1, 40_320, "api.aegis_timeout_minutes"),
    ("conflict_window_sec", 30, 900, "api.aegis_conflict_window"),
    (
        "conflict_message_threshold",
        2,
        30,
        "api.aegis_conflict_threshold",
    ),
    (
        "conflict_slowmode_sec",
        1,
        21_600,
        "api.aegis_conflict_slowmode",
    ),
    (
        "conflict_duration_min",
        1,
        240,
        "api.aegis_conflict_duration",
    ),
    (
        "harassment_window_min",
        5,
        1440,
        "api.aegis_harassment_window",
    ),
    (
        "harassment_threshold",
        2,
        20,
        "api.aegis_harassment_threshold",
    ),
    // Detections are deleted after a year: the window stays well under it.
    (
        "harassment_long_days",
        1,
        180,
        "api.aegis_harassment_long_days",
    ),
    (
        "harassment_long_threshold",
        3,
        100,
        "api.aegis_harassment_long_threshold",
    ),
    (
        "distress_threshold",
        50,
        100,
        "api.aegis_distress_threshold",
    ),
    (
        "distress_cooldown_hours",
        1,
        168,
        "api.aegis_distress_cooldown",
    ),
];

/// In the order the journal lists them. Its switch and the consent to share the
/// messages are buttons of the page.
#[form(
    schema = aegis_config,
    fields = [
        notify_member, analyze_toxicity, analyze_emotions, analyze_topics,
        analyze_messages, analyze_threads, analyze_voice_chats,
        analyze_exempt, analyze_edits, analyze_nicknames, analyze_tickets,
        ticket_priority_boost, conflict_enabled, harassment_enabled, distress_enabled,
        review_threshold, auto_threshold, warn_weight, timeout_minutes, conflict_window_sec,
        conflict_message_threshold, conflict_slowmode_sec, conflict_duration_min,
        harassment_window_min, harassment_threshold, harassment_long_days,
        harassment_long_threshold, distress_threshold, distress_cooldown_hours, auto_action,
        harassment_action, review_channel_id, distress_channel_id, exempt_channel_ids,
        exempt_role_ids
    ]
)]
pub struct AegisSettings;

impl AegisSettings {
    pub const NAME: &'static str = "aegis";
    pub const REVIEW_THRESHOLD: &'static str = "review_threshold";
    pub const AUTO_THRESHOLD: &'static str = "auto_threshold";

    /// Keeps the settings the page sent: those of the tab, without the weight of a
    /// warning nor the length of a timeout when the action isn't that one.
    pub fn keep_shown(&mut self, is_in_modules: bool) {
        let action = field_text(self.forms(), AUTO_ACTION).to_string();
        save_only::<Self>(self.forms_mut(), |name| {
            let is_of_modules = MODULES.iter().any(|module| name.starts_with(module));
            let is_shown = match name {
                WARN_WEIGHT => action == DELETE_AND_WARN,
                TIMEOUT => action == DELETE_AND_TIMEOUT,
                _ => true,
            };
            is_of_modules == is_in_modules && is_shown
        });
    }

    /// Gives the list `name` what the page offers in it.
    pub fn offer(&mut self, name: &str, offered: Vec<(String, String)>) {
        self.forms_mut().field_choices(name, "", offered);
        sent_in_camel_case::<Self>(self.forms_mut());
    }

    /// The bot acts alone above the staff's own threshold.
    pub fn check_thresholds(review: i32, auto: i32) -> Result<(), String> {
        if auto > review {
            Ok(())
        } else {
            Err(t("api.aegis_thresholds_invalid").into_owned())
        }
    }
}

#[async_trait]
impl RuniqueForm for AegisSettings {
    fn customize(form: &mut Forms) {
        for name in SWITCHES {
            toggle(form, name);
        }
        for (name, least, most, label) in NUMBERS {
            let limits = [least.to_string(), most.to_string()];
            let why = tf(
                "api.aegis_number_invalid",
                &[&*t(label), limits[0].as_str(), limits[1].as_str()],
            );
            let mut field = NumericField::integer(name)
                .min(f64::from(least), &why)
                .max(f64::from(most), &why);
            field.set_required(true, Some(&why));
            form.field(&field);
        }
        // `clean_field` refuses none.
        form.field_required(AUTO_ACTION, false)
            .field_required(HARASSMENT_ACTION, false);
        for name in [REVIEW_CHANNEL, DISTRESS_CHANNEL] {
            form.field(&ChoiceField::new(name));
        }
        for name in [EXEMPT_CHANNELS, EXEMPT_ROLES] {
            form.field(&ChoiceField::new(name).multiple());
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if !is_saved(self.forms(), name) {
            // A list that isn't saved must still read as one: empty does.
            if [EXEMPT_CHANNELS, EXEMPT_ROLES].contains(&name) {
                self.add_value(name, "");
            }
            return true;
        }
        let sent = field_text(self.forms(), name);
        let ids = ids_sent(self.forms(), name);
        let is_channel = sent.is_empty() || is_discord_id(sent);
        // Discord identifiers only, and not too many.
        let are_exempted = ids.len() <= MOST_EXEMPTED && ids.iter().all(|id| is_discord_id(id));
        let choice = "api.aegis_choice_invalid";
        let channel = "api.aegis_channel_invalid";
        let list = "api.aegis_list_invalid";
        let (is_right, why, label) = match name {
            AUTO_ACTION => (
                AUTO_ACTIONS.contains(&sent),
                choice,
                "api.aegis_auto_action",
            ),
            HARASSMENT_ACTION => (
                HARASSMENT_ACTIONS.contains(&sent),
                choice,
                "api.aegis_harassment_action",
            ),
            REVIEW_CHANNEL => (is_channel, channel, "api.aegis_review_channel"),
            DISTRESS_CHANNEL => (is_channel, channel, "api.aegis_distress_channel"),
            EXEMPT_CHANNELS => (are_exempted, list, "api.aegis_exempt_channels"),
            EXEMPT_ROLES => (are_exempted, list, "api.aegis_exempt_roles"),
            _ => return true,
        };
        if !is_right {
            return refuse_saying(self.forms_mut(), name, tf(why, &[&*t(label)]));
        }
        if [EXEMPT_CHANNELS, EXEMPT_ROLES].contains(&name) {
            self.add_value(name, &json!(once_each(ids)).to_string());
        }
        true
    }
}
