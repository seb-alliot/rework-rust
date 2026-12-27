//! `GET /tickets/config`: how the support of the server is set up. These
//! are settings of the server itself, even inside a network.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::enter;
use base_web::response::Failure;
use base_writing::format::merged;
use entities_servers::guild;
use guild_core::access::InGuild;

/// The settings as the page reads them. The secret of the mail relay is only for those
/// who may change them.
pub(crate) fn settings_as_json(server: &guild::Model, member: &InGuild) -> Value {
    let secret = server.ticket_inbound_email_secret.as_deref();
    let secret = secret.filter(|_| member.access.can_manage_settings());
    merged([
        json!({
            "ticketReplyProfiles": server.ticket_reply_profiles,
            "ticketRecordingNoticeEnabled": server.ticket_recording_notice_enabled,
            "ticketRecordingNoticeSeconds": server.ticket_recording_notice_seconds,
            "ticketRecordingNoticeText": server.ticket_recording_notice_text,
            "ticketSlaFirstResponseMinutes": server.ticket_sla_first_response_minutes,
            "ticketSlaResolutionHours": server.ticket_sla_resolution_hours,
            "ticketCategoryId": server.ticket_category_id,
            "ticketLogChannelId": server.ticket_log_channel_id,
            "ticketStaffRoleId": server.ticket_staff_role_id,
            "ticketStaffRoleIds": server.ticket_staff_role_ids.as_deref().unwrap_or_default(),
            "ticketSupervisorRoleIds": server.ticket_supervisor_role_ids.as_deref().unwrap_or_default(),
            "ticketPingRoleIds": server.ticket_ping_role_ids.as_deref().unwrap_or_default(),
            "ticketChannelId": server.ticket_channel_id,
            "ticketEmbedTitle": server.ticket_embed_title,
            "ticketEmbedDesc": server.ticket_embed_desc,
            "ticketEmbedButtonText": server.ticket_embed_button_text,
            "ticketEmbedColor": server.ticket_embed_color,
            "ticketEmbedType": server.ticket_embed_type,
            "ticketMode": server.ticket_mode,
            "ticketDmRelayChannelId": server.ticket_dm_relay_channel_id,
            "ticketTypes": server.ticket_types,
            "ticketFormEnabled": server.ticket_form_enabled,
            "ticketFormCustomFields": server.ticket_form_custom_fields,
            "ticketEmbedThumbnail": server.ticket_embed_thumbnail,
            "ticketEmbedImage": server.ticket_embed_image,
        }),
        json!({
            "ticketEmbedFooter": server.ticket_embed_footer,
            "ticketEmbedAuthorName": server.ticket_embed_author_name,
            "ticketEmbedAuthorIcon": server.ticket_embed_author_icon,
            "ticketWelcomeTitle": server.ticket_welcome_title,
            "ticketWelcomeDesc": server.ticket_welcome_desc,
            "ticketWelcomeColor": server.ticket_welcome_color,
            "ticketWelcomeThumbnail": server.ticket_welcome_thumbnail,
            "ticketWelcomeImage": server.ticket_welcome_image,
            "ticketWelcomeFooter": server.ticket_welcome_footer,
            "ticketAllowOverclaim": server.ticket_allow_overclaim,
            "ticketOverclaimPermission": server.ticket_overclaim_permission,
            "ticketAutoClaimOnReply": server.ticket_auto_claim_on_reply,
            "ticketInactivityEnabled": server.ticket_inactivity_enabled,
            "ticketInactivityHours": server.ticket_inactivity_hours,
            "ticketInactivityMessage": server.ticket_inactivity_message,
            "ticketStaffReminderEnabled": server.ticket_staff_reminder_enabled,
            "ticketStaffReminderMinutes": server.ticket_staff_reminder_minutes,
            "ticketStaffReminderTarget": server.ticket_staff_reminder_target,
            "ticketStaffReminderChannelId": server.ticket_staff_reminder_channel_id,
            "ticketSatisfactionCommentEnabled": server.ticket_satisfaction_comment_enabled,
            "ticketSatisfactionCommentQuestion": server.ticket_satisfaction_comment_question,
            "ticketSatisfactionCommentTimeout": server.ticket_satisfaction_comment_timeout,
            "ticketSatisfactionLogChannelId": server.ticket_satisfaction_log_channel_id,
            "ticketSatisfactionLogAnonymous": server.ticket_satisfaction_log_anonymous,
            "ticketLockUntilClaim": server.ticket_lock_until_claim,
        }),
        json!({
            "ticketApprovalEnabled": server.ticket_approval_enabled,
            "ticketApprovalChannelId": server.ticket_approval_channel_id,
            "ticketArchiveCategoryId": server.ticket_archive_category_id,
            "ticketArchiveKeepOpenerView": server.ticket_archive_keep_opener_view,
            "ticketHistoryPanelEnabled": server.ticket_history_panel_enabled,
            "ticketSelfReopenEnabled": server.ticket_self_reopen_enabled,
            "ticketSelfDeleteEnabled": server.ticket_self_delete_enabled,
            "ticketQuotaOpenEnabled": server.ticket_quota_open_enabled,
            "ticketQuotaOpenMax": server.ticket_quota_open_max,
            "ticketQuotaCooldownEnabled": server.ticket_quota_cooldown_enabled,
            "ticketQuotaCooldownMinutes": server.ticket_quota_cooldown_minutes,
            "ticketQuotaPeriodEnabled": server.ticket_quota_period_enabled,
            "ticketQuotaPeriodMax": server.ticket_quota_period_max,
            "ticketQuotaPeriodHours": server.ticket_quota_period_hours,
            "ticketQuotaStaffLoadMode": server.ticket_quota_staff_load_mode,
            "ticketQuotaStaffLoadMax": server.ticket_quota_staff_load_max,
            "ticketQuotaStaffLoadBypassRoleIds": server.ticket_quota_staff_load_bypass_role_ids.as_deref().unwrap_or_default(),
            "ticketQuotaReopenEnabled": server.ticket_quota_reopen_enabled,
            "ticketQuotaReopenMax": server.ticket_quota_reopen_max,
            "ticketWebFormEnabled": server.ticket_web_form_enabled,
            "ticketWebSlug": server.ticket_web_slug,
            "ticketInboundEmailEnabled": server.ticket_inbound_email_enabled,
            "ticketInboundEmailAddress": server.ticket_inbound_email_address,
            "ticketInboundEmailSecret": secret,
        }),
        json!({
            "ticketAutoAssignEnabled": server.ticket_auto_assign_enabled,
            "ticketInactivityCloseEnabled": server.ticket_inactivity_close_enabled,
            "ticketInactivityCloseHours": server.ticket_inactivity_close_hours,
            "ticketSupportHours": server.ticket_support_hours,
            "ticketOutOfHoursMode": server.ticket_out_of_hours_mode,
            "ticketOutOfHoursMessage": server.ticket_out_of_hours_message,
            "ticketAiEnabled": server.ticket_ai_enabled,
            "ticketAiAutoReplyEnabled": server.ticket_ai_auto_reply_enabled,
            "ticketKbSuggestEnabled": server.ticket_kb_suggest_enabled,
            "ticketApprovalsRequired": server.ticket_approvals_required,
            "ticketTranscriptEnd": server.ticket_transcript_end,
            "ticketTranscriptSkipClosed": server.ticket_transcript_skip_closed,
            "ticketTranscriptDmOpener": server.ticket_transcript_dm_opener,
            "ticketTranscriptDmStaff": server.ticket_transcript_dm_staff,
            "ticketPanelShowTypes": server.ticket_panel_show_types,
            "ticketSlaAlertsEnabled": server.ticket_sla_alerts_enabled,
            "ticketSlaEscalatePriority": server.ticket_sla_escalate_priority,
        }),
    ])
}

/// `GET /tickets/config`: the settings as they are, not wrapped in anything.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let server = guild::Entity::find_by_id(member.guild_id.clone())
        .one(db)
        .await?;
    let settings = server
        .as_ref()
        .map_or_else(|| json!({}), |server| settings_as_json(server, &member));
    Ok(Json(settings).into_response())
}
