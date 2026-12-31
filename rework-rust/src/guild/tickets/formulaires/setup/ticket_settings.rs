//! `POST /dashboard/{guild_id}/tickets/config/save`: how the tickets of the server work.
//! The page sends every setting at once, shown or not.
//! `guild::tickets::change_settings` saves them, and holds its own route to the same
//! rules; it also keeps the secret of the mail relay, and looks for another server with
//! the same address.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{
    setting_rules::{BOXES, NUMBERS, OBJECTIVES},
    ticket_lists::{KINDS, MOST_PROFILES, PROFILES, TicketKind, TicketProfile, places_in},
};
use entities_servers::guild;
use form_shared::{
    leave_labels_to_page, name_field_as, refuse,
    sent_columns::{as_list, as_typed, make_whole, words_or_none},
    sent_in_camel_case,
    settings_parts::{CheckedFields, field_text, several_ids, toggle},
};

/// The address of the form members open a ticket with, outside Discord.
const ADDRESS: &str = "ticket_web_slug";
/// The secret of the mail relay: `guild::tickets::change_settings` writes its column.
const SECRET: &str = "mail_secret";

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
        ticket_allow_overclaim, ticket_overclaim_permission, ticket_auto_claim_on_reply,
        ticket_inactivity_enabled, ticket_inactivity_hours, ticket_inactivity_message,
        ticket_staff_reminder_enabled, ticket_staff_reminder_minutes,
        ticket_staff_reminder_target, ticket_staff_reminder_channel_id,
        ticket_satisfaction_comment_enabled, ticket_satisfaction_comment_question,
        ticket_satisfaction_comment_timeout, ticket_satisfaction_log_channel_id,
        ticket_satisfaction_log_anonymous, ticket_lock_until_claim, ticket_approval_enabled,
        ticket_approval_channel_id, ticket_archive_category_id, ticket_archive_keep_opener_view,
        ticket_history_panel_enabled, ticket_self_reopen_enabled, ticket_self_delete_enabled,
        ticket_web_form_enabled, ticket_web_slug, ticket_inbound_email_enabled,
        ticket_inbound_email_address, ticket_recording_notice_enabled,
        ticket_recording_notice_seconds, ticket_recording_notice_text,
        ticket_quota_open_enabled, ticket_quota_open_max, ticket_quota_cooldown_enabled,
        ticket_quota_cooldown_minutes, ticket_quota_period_enabled, ticket_quota_period_max,
        ticket_quota_period_hours, ticket_quota_staff_load_mode, ticket_quota_staff_load_max,
        ticket_quota_staff_load_bypass_role_ids, ticket_quota_reopen_enabled,
        ticket_quota_reopen_max, ticket_sla_first_response_minutes, ticket_sla_resolution_hours,
        ticket_auto_assign_enabled, ticket_inactivity_close_enabled,
        ticket_inactivity_close_hours, ticket_out_of_hours_mode, ticket_out_of_hours_message,
        ticket_ai_enabled, ticket_ai_auto_reply_enabled, ticket_kb_suggest_enabled,
        ticket_approvals_required, ticket_transcript_end, ticket_transcript_skip_closed,
        ticket_transcript_dm_opener, ticket_transcript_dm_staff, ticket_panel_show_types,
        ticket_sla_alerts_enabled, ticket_sla_escalate_priority
    ]
)]
pub struct TicketSettings;

impl TicketSettings {
    pub const NAME: &'static str = "ticket_config";

    /// Brings its numbers back to whole ones. After `request.form`.
    pub fn with_whole_numbers(&mut self) {
        let numbers = NUMBERS.iter().map(|(name, ..)| *name);
        let objectives = OBJECTIVES.iter().map(|(name, _)| *name);
        let names: Vec<&str> = numbers.chain(objectives).collect();
        make_whole(self.forms_mut(), &names);
    }

    pub fn address(&self) -> Option<String> {
        words_or_none(self.forms(), ADDRESS)
    }

    pub fn secret(&self) -> &str {
        field_text(self.forms(), SECRET)
    }

    pub fn takes_mails(&self) -> bool {
        self.is_on("ticket_inbound_email_enabled")
    }

    /// The kinds of tickets, in the order of the page. `sent`: what the browser sent,
    /// whose token was checked.
    pub fn kinds(sent: &StrMap) -> Value {
        let places = places_in(sent, KINDS).into_iter();
        let kinds: Vec<Value> = places
            .map(|at| Value::Object(TicketKind::sent_at(sent, at)))
            .collect();
        json!(kinds)
    }

    /// The profiles of the staff, in the order of the page.
    pub fn profiles(sent: &StrMap) -> Value {
        let places = places_in(sent, PROFILES).into_iter();
        let profiles: Vec<Value> = places
            .filter(|at| *at < MOST_PROFILES)
            .map(|at| Value::Object(TicketProfile::sent_at(sent, at)))
            .collect();
        json!(profiles)
    }
}

/// Gives the field `name` the value it has until the browser sends another.
fn prefill(form: &mut Forms, name: &str, usual: &str) {
    if let Some(field) = form.field_mut(name) {
        field.set_value(usual);
    }
}

#[async_trait]
impl RuniqueForm for TicketSettings {
    fn customize(form: &mut Forms) {
        // Nothing is asked for: a setting left empty has a usual value.
        for name in <Self as ModelForm>::fields().unwrap_or_default() {
            let usual = NUMBERS.iter().find(|(number, ..)| number == name);
            if let Some((_, usual, _)) = usual {
                form.field_required(name, false);
                prefill(form, name, &usual.to_string());
            } else if OBJECTIVES.iter().any(|(objective, _)| objective == name) {
                form.field_required(name, false);
            } else if BOXES.contains(name) {
                toggle(form, name);
            } else if name.ends_with("_role_ids") {
                several_ids(form, name);
            } else {
                as_typed(form, &[*name]);
            }
        }
        prefill(form, "ticket_overclaim_permission", "ANY");
        as_typed(form, &[SECRET]);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        name_field_as(form, SECRET, "ticketInboundEmailSecret");
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name.ends_with("_role_ids") {
            as_list(self.forms_mut(), name);
        }
        if name != ADDRESS {
            return true;
        }
        match Self::address_in(field_text(self.forms(), name)) {
            Ok(address) => {
                self.add_value(name, &address.unwrap_or_default());
                true
            }
            Err(why) => refuse(self.forms_mut(), name, why),
        }
    }
}
