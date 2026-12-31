//! Every channel and role the modules were given.
use runique::sea_orm::{self, DerivePartialModel};

use super::CHANNELS_PAGE;
use Target::{Channel, Role};
use entities_servers::guild;

/// The channels and the roles the server chose, without the rest of its row.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
pub(super) struct ChosenByServer {
    log_channel_id: Option<String>,
    sanction_alert_channel_id: Option<String>,
    moderator_role_id: Option<String>,
    base_staff_role_id: Option<String>,
    chief_staff_role_id: Option<String>,
    regulation_channel_id: Option<String>,
    regulation_role_id: Option<String>,
    public_channel_id: Option<String>,
    config_channel_id: Option<String>,
    staff_announcement_channel_id: Option<String>,
    meeting_announcement_channel_id: Option<String>,
    meeting_voice_channel_id: Option<String>,
    event_announcement_channel_id: Option<String>,
    news_channel_id: Option<String>,
    digest_channel_id: Option<String>,
    ticket_category_id: Option<String>,
    ticket_channel_id: Option<String>,
    ticket_staff_role_id: Option<String>,
    ticket_log_channel_id: Option<String>,
    ticket_approval_channel_id: Option<String>,
    ticket_archive_category_id: Option<String>,
    recruitment_category_id: Option<String>,
    recruitment_log_channel_id: Option<String>,
    verification_channel_id: Option<String>,
    verification_role_id: Option<String>,
    verification_log_channel_id: Option<String>,
    temp_voice_channel_id: Option<String>,
    temp_voice_category_id: Option<String>,
    economy_channel_id: Option<String>,
    drop_channel_id: Option<String>,
}

#[derive(Clone, Copy)]
pub(super) enum Target {
    Channel,
    Role,
}

/// A setting of a server naming a channel or a role.
pub(super) struct Reference {
    pub(super) value: fn(&ChosenByServer) -> &Option<String>,
    /// The name the page knows it by.
    pub(super) key: &'static str,
    pub(super) target: Target,
    /// The key of its label.
    pub(super) label: &'static str,
    /// Where to change it.
    pub(super) page: &'static str,
}

const SANCTIONS: &str = "/security/sanctions/settings";
const VERIFICATION: &str = "/security/accounts/verification";
const TICKETS: &str = "/tickets/config";

macro_rules! references {
    ($($target:ident $value:ident $key:literal $label:literal $page:expr;)*) => {
        [$(Reference {
            value: |chosen| &chosen.$value,
            key: $key,
            target: $target,
            label: $label,
            page: $page,
        }),*]
    };
}

/// Kept by hand: some columns name a YouTube channel, others serve no more.
pub(super) static REFERENCES: [Reference; 30] = references![
    Channel log_channel_id "logChannelId" "bot.setup_step_logs_label" "/logs/settings";
    Channel sanction_alert_channel_id "sanctionAlertChannelId" "bot.setup_step_sanction_alerts_label" SANCTIONS;
    Role moderator_role_id "moderatorRoleId" "bot.setup_step_moderator_role_label" SANCTIONS;
    Role base_staff_role_id "baseStaffRoleId" "dashboard.sm_field_base_role" CHANNELS_PAGE;
    Role chief_staff_role_id "chiefStaffRoleId" "api.home_fault_chief_staff_role" CHANNELS_PAGE;
    Channel regulation_channel_id "regulationChannelId" "api.home_fault_rules_channel" "/regulation";
    Role regulation_role_id "regulationRoleId" "api.home_fault_rules_role" "/regulation";
    Channel public_channel_id "publicChannelId" "dashboard.mig_set_welcome" "/announcement/welcome";
    Channel config_channel_id "configChannelId" "api.home_fault_config_channel" CHANNELS_PAGE;
    Channel staff_announcement_channel_id "staffAnnouncementChannelId" "api.home_fault_staff_announcements_channel" CHANNELS_PAGE;
    Channel meeting_announcement_channel_id "meetingAnnouncementChannelId" "api.home_fault_meeting_announcements_channel" "/planning/meeting";
    Channel meeting_voice_channel_id "meetingVoiceChannelId" "api.home_fault_meeting_voice_channel" "/planning/meeting";
    Channel event_announcement_channel_id "eventAnnouncementChannelId" "api.home_fault_event_announcements_channel" "/events";
    Channel news_channel_id "newsChannelId" "api.home_fault_news_channel" "/news/configs";
    Channel digest_channel_id "digestChannelId" "api.home_fault_digest_channel" CHANNELS_PAGE;
    Channel ticket_category_id "ticketCategoryId" "dashboard.mig_set_ticket_category" TICKETS;
    Channel ticket_channel_id "ticketChannelId" "api.home_fault_ticket_panel_channel" TICKETS;
    Role ticket_staff_role_id "ticketStaffRoleId" "api.home_fault_ticket_staff_role" TICKETS;
    Channel ticket_log_channel_id "ticketLogChannelId" "dashboard.mig_set_ticket_logs" TICKETS;
    Channel ticket_approval_channel_id "ticketApprovalChannelId" "api.home_fault_ticket_approval_channel" TICKETS;
    Channel ticket_archive_category_id "ticketArchiveCategoryId" "api.home_fault_ticket_archive_category" TICKETS;
    Channel recruitment_category_id "recruitmentCategoryId" "api.home_fault_recruitment_category" "/recruitment";
    Channel recruitment_log_channel_id "recruitmentLogChannelId" "api.home_fault_recruitment_log_channel" "/recruitment";
    Channel verification_channel_id "verificationChannelId" "dashboard.da_verify_channel" VERIFICATION;
    Role verification_role_id "verificationRoleId" "dashboard.da_verified_role" VERIFICATION;
    Channel verification_log_channel_id "verificationLogChannelId" "api.home_fault_verification_log_channel" VERIFICATION;
    Channel temp_voice_channel_id "tempVoiceChannelId" "api.home_fault_temp_voice_channel" "/channels-management";
    Channel temp_voice_category_id "tempVoiceCategoryId" "api.home_fault_temp_voice_category" "/channels-management";
    Channel economy_channel_id "economyChannelId" "api.home_fault_economy_channel" "/economy/config";
    Channel drop_channel_id "dropChannelId" "api.home_fault_drops_channel" "/drops";
];
