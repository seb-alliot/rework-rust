//! `PATCH /api/dashboard/guilds/{guild_id}/aegis`: the settings of Aegis
//! (`guild::automod::aegis::configure`). One wrong value refuses the whole.
use runique::{
    prelude::{serde_json::json, *},
    translation::{t, tf},
};

use crate::{
    common::format::is_discord_id,
    entities::aegis_config,
    formulaires::shared::{
        ids_in, leave_labels_to_page, refuse, refuse_saying, sent_in_camel_case,
    },
};

const REVIEW: &str = "review_threshold";
const AUTO: &str = "auto_threshold";
const CONSENT: &str = "training_consent";

const AUTO_ACTIONS: [&str; 3] = ["DELETE", "DELETE_AND_WARN", "DELETE_AND_TIMEOUT"];
const HARASSMENT_ACTIONS: [&str; 2] = ["ALERT", "TIMEOUT"];
const MOST_EXEMPTED: usize = 100;

/// Each number, its limits and the key of its name.
const NUMBERS: [(&str, i32, i32, &str); 14] = [
    (REVIEW, 50, 99, "api.aegis_review_threshold"),
    (AUTO, 50, 100, "api.aegis_auto_threshold"),
    ("warn_weight", 0, 3, "api.aegis_warn_weight"),
    ("timeout_minutes", 1, 40_320, "api.aegis_timeout_minutes"),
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

#[form(
    schema = aegis_config,
    fields = [
        enabled, notify_member, analyze_messages, analyze_threads, analyze_voice_chats,
        analyze_exempt, analyze_edits, analyze_nicknames, analyze_tickets,
        ticket_priority_boost, conflict_enabled, harassment_enabled, distress_enabled,
        review_threshold, auto_threshold, warn_weight, timeout_minutes, conflict_window_sec,
        conflict_message_threshold, conflict_slowmode_sec, conflict_duration_min,
        harassment_window_min, harassment_threshold, harassment_long_days,
        harassment_long_threshold, distress_threshold, distress_cooldown_hours, auto_action,
        harassment_action, review_channel_id, distress_channel_id, exempt_channel_ids,
        exempt_role_ids, training_consent
    ]
)]
pub struct AegisSettings;

impl AegisSettings {
    pub const NAME: &'static str = "aegis";
}

#[async_trait]
impl RuniqueForm for AegisSettings {
    fn customize(form: &mut Forms) {
        for (name, least, most, label) in NUMBERS {
            let limits = [least.to_string(), most.to_string()];
            let why = tf(
                "api.aegis_number_invalid",
                &[&*t(label), limits[0].as_str(), limits[1].as_str()],
            );
            form.field(
                &NumericField::integer(name)
                    .min(f64::from(least), &why)
                    .max(f64::from(most), &why),
            );
        }
        form.field_required("auto_action", false)
            .field_required("harassment_action", false);
        // Unlike a box, it tells a question never answered from a refusal.
        form.field(&HiddenField::new(CONSENT));
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        let (is_right, why, label) = match name {
            _ if sent.is_empty() => return true,
            CONSENT if ["true", "false"].contains(&sent) => return true,
            CONSENT => return refuse(self.forms_mut(), name, "api.aegis_consent_invalid"),
            "auto_action" => (
                AUTO_ACTIONS.contains(&sent),
                "api.aegis_choice_invalid",
                "api.aegis_auto_action",
            ),
            "harassment_action" => (
                HARASSMENT_ACTIONS.contains(&sent),
                "api.aegis_choice_invalid",
                "api.aegis_harassment_action",
            ),
            "review_channel_id" => (
                is_discord_id(sent),
                "api.aegis_channel_invalid",
                "api.aegis_review_channel",
            ),
            "distress_channel_id" => (
                is_discord_id(sent),
                "api.aegis_channel_invalid",
                "api.aegis_distress_channel",
            ),
            "exempt_channel_ids" => (
                are_exempted(sent),
                "api.aegis_list_invalid",
                "api.aegis_exempt_channels",
            ),
            "exempt_role_ids" => (
                are_exempted(sent),
                "api.aegis_list_invalid",
                "api.aegis_exempt_roles",
            ),
            _ => return true,
        };
        if !is_right {
            return refuse_saying(self.forms_mut(), name, tf(why, &[&*t(label)]));
        }
        if name.starts_with("exempt_") {
            let ids = json!(ids_in(sent, MOST_EXEMPTED)).to_string();
            self.add_value(name, &ids);
        }
        true
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        let refused =
            |name: &str, why: &str| Err(StrMap::from([(name.to_string(), t(why).into_owned())]));
        let (review, auto) = (self.cleaned::<i32>(REVIEW), self.cleaned::<i32>(AUTO));
        if review
            .zip(auto)
            .is_some_and(|(review, auto)| auto <= review)
        {
            return refused(AUTO, "api.aegis_thresholds_invalid");
        }
        // The question about sharing the messages comes before the first run.
        let is_started = self.cleaned::<bool>("enabled") == Some(true);
        if is_started && self.form.fields()[CONSENT].value().is_empty() {
            return refused(CONSENT, "api.aegis_consent_missing");
        }
        Ok(())
    }
}

/// Discord identifiers only, and not too many.
fn are_exempted(sent: &str) -> bool {
    serde_json::from_str::<Vec<String>>(sent)
        .is_ok_and(|ids| ids.len() <= MOST_EXEMPTED && ids.iter().all(|id| is_discord_id(id)))
}
