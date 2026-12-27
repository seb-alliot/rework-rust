//! What the form of the settings of the tickets writes, once it is valid.
use runique::prelude::*;

use super::ticket_settings::TicketSettings;
use entities_servers::guild::ActiveModel;
use form_shared::{
    sent_columns::{listed, words_or_none},
    settings_parts::field_text,
};

impl TicketSettings {
    pub(super) fn is_on(&self, name: &str) -> bool {
        self.cleaned(name).unwrap_or_default()
    }

    fn text(&self, name: &str) -> String {
        field_text(self.forms(), name).to_string()
    }

    fn kept(&self, name: &str) -> Option<String> {
        words_or_none(self.forms(), name)
    }

    /// An emptied number counts as 0.
    fn number(&self, name: &str) -> i32 {
        let number = self.cleaned::<i32>(name).map_or(0.0, f64::from);
        Self::within(name, Some(number))
    }

    fn target(&self, name: &str) -> Option<i32> {
        Self::objective(name, self.cleaned::<i32>(name).map(f64::from))
    }

    fn choice(&self, name: &str) -> String {
        Self::one_of(name, Some(field_text(self.forms(), name)))
    }

    fn roles(&self, name: &str) -> Option<Vec<String>> {
        let ids = listed(self.forms(), name);
        Some(Self::roles_among(ids.iter().map(String::as_str)))
    }

    fn colour_of(&self, name: &str) -> String {
        Self::colour(self.kept(name))
    }

    fn cut_text(&self, name: &str) -> String {
        Self::cut_for(name, field_text(self.forms(), name)).to_string()
    }

    /// What the form writes, once it is valid, without the lists nor the secret. An
    /// emptied text is written empty: the bot then uses its own, in the language of the
    /// server.
    pub fn changes(&self) -> ActiveModel {
        self.with_automations(self.with_limits(self.with_rules(self.looks())))
    }

    fn looks(&self) -> ActiveModel {
        ActiveModel {
            ticket_category_id: Set(self.kept("ticket_category_id")),
            ticket_log_channel_id: Set(self.kept("ticket_log_channel_id")),
            ticket_staff_role_id: Set(self.kept("ticket_staff_role_id")),
            ticket_staff_role_ids: Set(self.roles("ticket_staff_role_ids")),
            ticket_supervisor_role_ids: Set(self.roles("ticket_supervisor_role_ids")),
            ticket_ping_role_ids: Set(self.roles("ticket_ping_role_ids")),
            ticket_channel_id: Set(self.kept("ticket_channel_id")),
            ticket_embed_title: Set(self.text("ticket_embed_title")),
            ticket_embed_desc: Set(self.text("ticket_embed_desc")),
            ticket_embed_button_text: Set(self.text("ticket_embed_button_text")),
            ticket_embed_color: Set(self.colour_of("ticket_embed_color")),
            ticket_embed_type: Set(self.choice("ticket_embed_type")),
            ticket_embed_thumbnail: Set(self.kept("ticket_embed_thumbnail")),
            ticket_embed_image: Set(self.kept("ticket_embed_image")),
            ticket_embed_footer: Set(self.kept("ticket_embed_footer")),
            ticket_embed_author_name: Set(self.kept("ticket_embed_author_name")),
            ticket_embed_author_icon: Set(self.kept("ticket_embed_author_icon")),
            ticket_welcome_title: Set(self.text("ticket_welcome_title")),
            ticket_welcome_desc: Set(self.text("ticket_welcome_desc")),
            ticket_welcome_color: Set(self.colour_of("ticket_welcome_color")),
            ticket_welcome_thumbnail: Set(self.kept("ticket_welcome_thumbnail")),
            ticket_welcome_image: Set(self.kept("ticket_welcome_image")),
            ticket_welcome_footer: Set(self.text("ticket_welcome_footer")),
            ticket_mode: Set(self.choice("ticket_mode")),
            ticket_dm_relay_channel_id: Set(self.kept("ticket_dm_relay_channel_id")),
            // The page doesn't send them: each kind of ticket has its own questions.
            ticket_form_enabled: Set(true),
            ticket_form_custom_fields: Set(None),
            ..<ActiveModel as Default>::default()
        }
    }

    fn with_rules(&self, changes: ActiveModel) -> ActiveModel {
        let inbound = self.cut_text("ticket_inbound_email_address");
        let notice = self.cut_text("ticket_recording_notice_text");
        let reminds_in = field_text(self.forms(), "ticket_staff_reminder_channel_id");
        ActiveModel {
            ticket_allow_overclaim: Set(self.is_on("ticket_allow_overclaim")),
            ticket_overclaim_permission: Set(self.text("ticket_overclaim_permission")),
            ticket_auto_claim_on_reply: Set(self.is_on("ticket_auto_claim_on_reply")),
            ticket_inactivity_enabled: Set(self.is_on("ticket_inactivity_enabled")),
            ticket_inactivity_hours: Set(self.number("ticket_inactivity_hours")),
            ticket_inactivity_message: Set(self.text("ticket_inactivity_message")),
            ticket_staff_reminder_enabled: Set(self.is_on("ticket_staff_reminder_enabled")),
            ticket_staff_reminder_minutes: Set(self.number("ticket_staff_reminder_minutes")),
            ticket_staff_reminder_target: Set(self.choice("ticket_staff_reminder_target")),
            ticket_staff_reminder_channel_id: Set(Self::reminder_channel(reminds_in)),
            ticket_satisfaction_comment_enabled: Set(
                self.is_on("ticket_satisfaction_comment_enabled")
            ),
            ticket_satisfaction_comment_question: Set(
                self.cut_text("ticket_satisfaction_comment_question")
            ),
            ticket_satisfaction_comment_timeout: Set(
                self.number("ticket_satisfaction_comment_timeout")
            ),
            ticket_satisfaction_log_channel_id: Set(self.kept("ticket_satisfaction_log_channel_id")),
            ticket_satisfaction_log_anonymous: Set(self.is_on("ticket_satisfaction_log_anonymous")),
            ticket_lock_until_claim: Set(self.is_on("ticket_lock_until_claim")),
            ticket_approval_enabled: Set(self.is_on("ticket_approval_enabled")),
            ticket_approval_channel_id: Set(self.kept("ticket_approval_channel_id")),
            ticket_archive_category_id: Set(self.kept("ticket_archive_category_id")),
            ticket_archive_keep_opener_view: Set(self.is_on("ticket_archive_keep_opener_view")),
            ticket_history_panel_enabled: Set(self.is_on("ticket_history_panel_enabled")),
            ticket_self_reopen_enabled: Set(self.is_on("ticket_self_reopen_enabled")),
            ticket_self_delete_enabled: Set(self.is_on("ticket_self_delete_enabled")),
            ticket_web_form_enabled: Set(self.is_on("ticket_web_form_enabled")),
            ticket_web_slug: Set(self.address()),
            ticket_inbound_email_enabled: Set(self.takes_mails()),
            ticket_inbound_email_address: Set((!inbound.is_empty()).then_some(inbound)),
            ticket_recording_notice_enabled: Set(self.is_on("ticket_recording_notice_enabled")),
            ticket_recording_notice_seconds: Set(self.number("ticket_recording_notice_seconds")),
            ticket_recording_notice_text: Set((!notice.is_empty()).then_some(notice)),
            ..changes
        }
    }

    fn with_limits(&self, changes: ActiveModel) -> ActiveModel {
        // The roles a full staff doesn't stop are kept as sent.
        let bypassed = listed(self.forms(), "ticket_quota_staff_load_bypass_role_ids");
        ActiveModel {
            ticket_quota_open_enabled: Set(self.is_on("ticket_quota_open_enabled")),
            ticket_quota_open_max: Set(self.number("ticket_quota_open_max")),
            ticket_quota_cooldown_enabled: Set(self.is_on("ticket_quota_cooldown_enabled")),
            ticket_quota_cooldown_minutes: Set(self.number("ticket_quota_cooldown_minutes")),
            ticket_quota_period_enabled: Set(self.is_on("ticket_quota_period_enabled")),
            ticket_quota_period_max: Set(self.number("ticket_quota_period_max")),
            ticket_quota_period_hours: Set(self.number("ticket_quota_period_hours")),
            ticket_quota_staff_load_mode: Set(self.choice("ticket_quota_staff_load_mode")),
            ticket_quota_staff_load_max: Set(self.number("ticket_quota_staff_load_max")),
            ticket_quota_staff_load_bypass_role_ids: Set(Some(bypassed)),
            ticket_quota_reopen_enabled: Set(self.is_on("ticket_quota_reopen_enabled")),
            ticket_quota_reopen_max: Set(self.number("ticket_quota_reopen_max")),
            ticket_sla_first_response_minutes: Set(self.target("ticket_sla_first_response_minutes")),
            ticket_sla_resolution_hours: Set(self.target("ticket_sla_resolution_hours")),
            ..changes
        }
    }

    /// What the bot does by itself, and what it keeps of a ticket. The caller makes sure
    /// that the automatic answer has a key to use.
    fn with_automations(&self, changes: ActiveModel) -> ActiveModel {
        ActiveModel {
            ticket_auto_assign_enabled: Set(self.is_on("ticket_auto_assign_enabled")),
            ticket_inactivity_close_enabled: Set(self.is_on("ticket_inactivity_close_enabled")),
            ticket_inactivity_close_hours: Set(self.number("ticket_inactivity_close_hours")),
            ticket_out_of_hours_mode: Set(self.choice("ticket_out_of_hours_mode")),
            ticket_out_of_hours_message: Set(self.cut_text("ticket_out_of_hours_message")),
            ticket_ai_enabled: Set(self.is_on("ticket_ai_enabled")),
            ticket_ai_auto_reply_enabled: Set(self.is_on("ticket_ai_auto_reply_enabled")),
            ticket_kb_suggest_enabled: Set(self.is_on("ticket_kb_suggest_enabled")),
            ticket_approvals_required: Set(self.number("ticket_approvals_required")),
            ticket_transcript_end: Set(self.choice("ticket_transcript_end")),
            ticket_transcript_skip_closed: Set(self.is_on("ticket_transcript_skip_closed")),
            ticket_transcript_dm_opener: Set(self.is_on("ticket_transcript_dm_opener")),
            ticket_transcript_dm_staff: Set(self.is_on("ticket_transcript_dm_staff")),
            ticket_panel_show_types: Set(self.is_on("ticket_panel_show_types")),
            ticket_sla_alerts_enabled: Set(self.is_on("ticket_sla_alerts_enabled")),
            ticket_sla_escalate_priority: Set(self.is_on("ticket_sla_escalate_priority")),
            ..changes
        }
    }
}
