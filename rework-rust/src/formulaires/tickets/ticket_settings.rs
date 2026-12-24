//! `PATCH /api/dashboard/guilds/{guild_id}/tickets/config`: how the tickets of
//! the server work (`guild::tickets::change_settings::change`). The page sends
//! every setting at once. `ticketTypes`, `ticketReplyProfiles` and
//! `ticketFormCustomFields` go as JSON, read by the route, which also keeps the
//! secret of the mail relay and looks for another server with the same address.
use std::ops::RangeInclusive;

use runique::prelude::{serde_json::json, *};

use super::web_address::is_address;
use crate::{
    common::{format::is_discord_id, sent_values::cut},
    entities::guild,
    formulaires::shared::{leave_labels_to_page, refuse, sent_as, sent_in_camel_case},
};

const USUAL_COLOUR: &str = "#5865F2";
const MINUTES_IN_A_WEEK: i32 = 7 * 24 * 60;
const HOURS_IN_A_MONTH: i32 = 30 * 24;
const MOST_ROLES: usize = 25;

/// Where the page types the secret of the mail relay. Not the column itself:
/// Runique would keep only a hash of it, and the relay needs the secret.
const SECRET: &str = "mail_secret";

/// The lists of values: the first is the usual one, for anything else.
const CHOICES: [(&str, &[&str]); 4] = [
    ("ticket_embed_type", &["BUTTONS", "DROPDOWN"]),
    ("ticket_mode", &["CHANNEL", "DM", "THREAD"]),
    (
        "ticket_staff_reminder_target",
        &["TICKET", "DASHBOARD", "CHANNEL"],
    ),
    ("ticket_quota_staff_load_mode", &["OFF", "WARN", "BLOCK"]),
];

/// The numbers, with their usual value and their limits. A quota is at least 1:
/// one of 0 would close the feature without a word, which its switch is for.
const NUMBERS: [(&str, &str, RangeInclusive<i32>); 10] = [
    ("ticket_inactivity_hours", "24", i32::MIN..=i32::MAX),
    ("ticket_staff_reminder_minutes", "60", 1..=MINUTES_IN_A_WEEK),
    ("ticket_satisfaction_comment_timeout", "120", 30..=900),
    ("ticket_recording_notice_seconds", "10", 5..=30),
    ("ticket_quota_open_max", "1", 1..=50),
    ("ticket_quota_cooldown_minutes", "30", 1..=MINUTES_IN_A_WEEK),
    ("ticket_quota_period_max", "5", 1..=500),
    ("ticket_quota_period_hours", "24", 1..=HOURS_IN_A_MONTH),
    ("ticket_quota_staff_load_max", "5", 1..=200),
    ("ticket_quota_reopen_max", "3", 1..=50),
];

/// How soon a ticket is to be answered: the longest, none for 0 and below.
const OBJECTIVES: [(&str, i32); 2] = [
    ("ticket_sla_first_response_minutes", MINUTES_IN_A_WEEK),
    ("ticket_sla_resolution_hours", HOURS_IN_A_MONTH),
];

/// What is longer is cut.
const LONGEST: [(&str, usize); 3] = [
    ("ticket_satisfaction_comment_question", 200),
    ("ticket_inbound_email_address", 160),
    ("ticket_recording_notice_text", 3000),
];

#[form(
    schema = guild,
    fields = [
        ticket_category_id, ticket_log_channel_id, ticket_staff_role_id, ticket_staff_role_ids,
        ticket_supervisor_role_ids, ticket_ping_role_ids, ticket_channel_id, ticket_embed_title,
        ticket_embed_desc, ticket_embed_button_text, ticket_embed_color, ticket_embed_type,
        ticket_embed_thumbnail, ticket_embed_image, ticket_embed_footer,
        ticket_embed_author_name, ticket_embed_author_icon, ticket_welcome_title,
        ticket_welcome_desc, ticket_welcome_color, ticket_welcome_thumbnail,
        ticket_welcome_image, ticket_welcome_footer, ticket_mode, ticket_dm_relay_channel_id,
        ticket_form_enabled, ticket_allow_overclaim, ticket_overclaim_permission,
        ticket_auto_claim_on_reply, ticket_inactivity_enabled, ticket_inactivity_hours,
        ticket_inactivity_message, ticket_staff_reminder_enabled, ticket_staff_reminder_minutes,
        ticket_staff_reminder_target, ticket_staff_reminder_channel_id,
        ticket_satisfaction_comment_enabled, ticket_satisfaction_comment_question,
        ticket_satisfaction_comment_timeout, ticket_satisfaction_log_channel_id,
        ticket_satisfaction_log_anonymous, ticket_lock_until_claim, ticket_approval_enabled,
        ticket_approval_channel_id, ticket_archive_category_id, ticket_archive_keep_opener_view,
        ticket_history_panel_enabled, ticket_self_reopen_enabled, ticket_self_delete_enabled,
        ticket_web_form_enabled, ticket_web_slug, ticket_inbound_email_enabled,
        ticket_inbound_email_address,
        ticket_recording_notice_enabled, ticket_recording_notice_seconds,
        ticket_recording_notice_text, ticket_quota_open_enabled, ticket_quota_open_max,
        ticket_quota_cooldown_enabled, ticket_quota_cooldown_minutes,
        ticket_quota_period_enabled, ticket_quota_period_max, ticket_quota_period_hours,
        ticket_quota_staff_load_mode, ticket_quota_staff_load_max,
        ticket_quota_staff_load_bypass_role_ids, ticket_quota_reopen_enabled,
        ticket_quota_reopen_max, ticket_sla_first_response_minutes, ticket_sla_resolution_hours
    ]
)]
pub struct TicketSettings;

impl TicketSettings {
    /// The server of the address: its own row, even inside a network.
    pub const NAME: &'static str = "guild";
}

#[async_trait]
impl RuniqueForm for TicketSettings {
    fn customize(form: &mut Forms) {
        // Never shown: Runique keeps a password out of the page.
        form.field(&TextField::password(SECRET).no_hash());
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        sent_as(form, SECRET, "ticketInboundEmailSecret");
        // Nothing is asked for: a setting left empty has a usual value.
        for name in Self::fields().unwrap_or_default() {
            form.field_required(name, false);
        }
        for (name, usual, _) in NUMBERS {
            if let Some(field) = form.field_mut(name) {
                field.set_value(usual);
            }
        }
        if let Some(permission) = form.field_mut("ticket_overclaim_permission") {
            permission.set_value("ANY");
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if let Some((_, _, limits)) = NUMBERS.iter().find(|(number, ..)| *number == name) {
            let number = self.cleaned::<i32>(name).unwrap_or_default();
            let number = number.clamp(*limits.start(), *limits.end());
            self.add_value(name, &number.to_string());
            return true;
        }
        if let Some((_, longest)) = OBJECTIVES.iter().find(|(objective, _)| *objective == name) {
            let objective = self.cleaned::<i32>(name).filter(|number| *number > 0);
            let objective = objective.map(|number| number.min(*longest).to_string());
            self.add_value(name, &objective.unwrap_or_default());
            return true;
        }
        if name.ends_with("_role_ids") {
            let mut roles = self.cleaned::<Vec<String>>(name).unwrap_or_default();
            // The roles a full staff doesn't stop are kept as sent.
            if name != "ticket_quota_staff_load_bypass_role_ids" {
                let mut known = HashSet::new();
                roles.retain(|role_id| is_discord_id(role_id) && known.insert(role_id.clone()));
                roles.truncate(MOST_ROLES);
            }
            self.add_value(name, &json!(roles).to_string());
            return true;
        }
        let sent = self.cleaned::<String>(name).unwrap_or_default();
        if let Some((_, known)) = CHOICES.iter().find(|(choice, _)| *choice == name) {
            if !known.contains(&sent.as_str()) {
                self.add_value(name, known[0]);
            }
        } else if let Some((_, longest)) = LONGEST.iter().find(|(text, _)| *text == name) {
            self.add_value(name, cut(&sent, *longest));
        } else if name.ends_with("_color") && sent.is_empty() {
            self.add_value(name, USUAL_COLOUR);
        } else if name == "ticket_staff_reminder_channel_id" {
            // It may be on another server, the staff's.
            let is_id = (15..=25).contains(&sent.len()) && sent.bytes().all(|b| b.is_ascii_digit());
            if !is_id {
                self.add_value(name, "");
            }
        } else if name == "ticket_web_slug" && !sent.is_empty() {
            let address = sent.to_lowercase();
            if !is_address(&address) {
                return refuse(&mut self.form, name, "api.ticket_address_invalid");
            }
            self.add_value(name, &address);
        }
        true
    }
}
