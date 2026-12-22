//! The moderation of a server: the messages kept, the sheet of a member, the
//! accounts linked together or suspected to be, the sanctions contested or
//! deleted and their evidence, the administrator permissions asked for, the
//! members who stopped showing up, what the bot refuses on its own (words,
//! emojis, tags, toxic messages), the protection against raids, and the care
//! of channels and threads.
use crate::{
    bot::relay::forward_to_bot,
    guild::{
        automod::{aegis, banned_words, emoji_bans, nickname_moderation, tag_automod},
        channels::{
            auto_threads, channel_health, channel_link_invites, management_settings,
            sticky_messages, thread_panels,
        },
        discord_logs,
        members::{double_accounts, ghost_members, member_profile, security_verification},
        message_logs,
        moderation::{admin_lock, ban_appeals, deleted_sanctions, evidence_files},
        raid_protection,
    },
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/message-logs" => delete(message_logs::remove_many), name = "message_logs",
        "/api/dashboard/guilds/{guild_id}/message-logs/search" => get(message_logs::read_found), name = "message_logs_search",
        "/api/dashboard/guilds/{guild_id}/message-logs/channels" => get(message_logs::read_channels), name = "message_logs_channels",
        "/api/dashboard/guilds/{guild_id}/message-logs/stats" => get(message_logs::read_state), name = "message_logs_stats",
        "/api/dashboard/guilds/{guild_id}/message-logs/config" => patch(message_logs::configure), name = "message_logs_config",
        "/api/dashboard/guilds/{guild_id}/message-logs/{message_log_id}" => delete(message_logs::remove), name = "message_log",
        "/api/dashboard/guilds/{guild_id}/members/{user_id}/summary" => get(member_profile::read_summary), name = "member_summary",
        "/api/dashboard/guilds/{guild_id}/members/{user_id}/timeline" => get(member_profile::read_timeline), name = "member_timeline",
        "/api/dashboard/guilds/{guild_id}/members/{user_id}/link" => post(double_accounts::link_member), name = "member_link",
        "/api/dashboard/guilds/{guild_id}/members/{user_id}/link/{target_id}" => delete(double_accounts::unlink_member), name = "member_unlink",
        "/api/dashboard/guilds/{guild_id}/linked-accounts" => get(double_accounts::read), name = "linked_accounts",
        "/api/dashboard/guilds/{guild_id}/linked-accounts/{id}" => patch(double_accounts::decide).delete(double_accounts::remove), name = "linked_account",
        "/api/dashboard/guilds/{guild_id}/detections/{user_id}/link" => post(double_accounts::link_detected), name = "detection_link",
        "/api/dashboard/guilds/{guild_id}/detections/{user_id}/dismiss" => post(double_accounts::dismiss), name = "detection_dismiss",
        "/api/dashboard/guilds/{guild_id}/detections/{user_id}/restore" => post(double_accounts::restore), name = "detection_restore",
        "/api/dashboard/guilds/{guild_id}/appeals" => get(ban_appeals::read), name = "appeals",
        "/api/dashboard/guilds/{guild_id}/appeals/config" => get(ban_appeals::read_settings).put(forward_to_bot), name = "appeals_config",
        "/api/dashboard/guilds/{guild_id}/appeals/blacklist" => get(ban_appeals::read_blacklist), name = "appeals_blacklist",
        "/api/dashboard/guilds/{guild_id}/appeals/blacklist/{user_id}" => delete(ban_appeals::remove_from_blacklist), name = "appeals_blacklisted",
        "/api/dashboard/guilds/{guild_id}/appeals/moderator-stats" => get(ban_appeals::read_moderators), name = "appeals_moderators",
        "/api/dashboard/guilds/{guild_id}/appeals/{appeal_id}" => get(ban_appeals::read_one), name = "appeal",
        "/api/dashboard/guilds/{guild_id}/admin-lock" => get(admin_lock::read), name = "admin_lock",
        "/api/dashboard/guilds/{guild_id}/admin-lock/{request_id}" => get(admin_lock::read_one), name = "admin_lock_request",
        "/api/dashboard/guilds/{guild_id}/ghost-members" => get(ghost_members::read), name = "ghost_members",
        "/api/dashboard/guilds/{guild_id}/ghost-members/config" => patch(ghost_members::configure), name = "ghost_members_config",
        "/api/dashboard/guilds/{guild_id}/ghost-members/recompute" => post(ghost_members::recompute), name = "ghost_members_recompute",
        "/api/dashboard/guilds/{guild_id}/ghost-members/runs" => get(ghost_members::read_runs), name = "ghost_members_runs",
        "/api/dashboard/guilds/{guild_id}/banned-words" => get(banned_words::read).post(banned_words::add), name = "banned_words",
        "/api/dashboard/guilds/{guild_id}/banned-words/{word_id}" => patch(banned_words::switch).delete(banned_words::remove), name = "banned_word",
        "/api/dashboard/guilds/{guild_id}/channel-health" => get(channel_health::read), name = "channel_health",
        "/api/dashboard/guilds/{guild_id}/channel-health/config" => put(channel_health::configure), name = "channel_health_config",
        "/api/dashboard/guilds/{guild_id}/channel-health/alerts/{alert_id}/resolve" => post(channel_health::resolve), name = "channel_health_alert_resolve",
        "/api/dashboard/guilds/{guild_id}/auto-thread" => get(auto_threads::read).patch(forward_to_bot), name = "auto_thread",
        // Listing the panels names the tags of the forums: the bot does it.
        "/api/dashboard/guilds/{guild_id}/auto-thread/panels" => post(thread_panels::add).get(forward_to_bot), name = "thread_panels",
        "/api/dashboard/guilds/{guild_id}/auto-thread/configs" => get(auto_threads::read_configs).post(forward_to_bot), name = "auto_thread_configs",
        "/api/dashboard/guilds/{guild_id}/auto-thread/configs/reorder" => post(auto_threads::reorder), name = "auto_thread_configs_reorder",
        "/api/dashboard/guilds/{guild_id}/auto-thread/configs/{id}" => delete(auto_threads::remove).put(forward_to_bot), name = "auto_thread_config",
        "/api/dashboard/guilds/{guild_id}/auto-thread/configs/{id}/duplicate" => post(auto_threads::duplicate), name = "auto_thread_config_duplicate",
        // `emoji-bans/search`, which the bot answers, has the shape of a rule's address.
        "/api/dashboard/guilds/{guild_id}/emoji-bans/{id}" => delete(emoji_bans::remove).get(forward_to_bot), name = "emoji_ban",
        "/api/dashboard/guilds/{guild_id}/tag-automod" => get(forward_to_bot).patch(tag_automod::settings::configure), name = "tag_automod",
        "/api/dashboard/guilds/{guild_id}/tag-automod/search" => get(tag_automod::servers::read_found), name = "tag_automod_search",
        "/api/dashboard/guilds/{guild_id}/tag-automod/rules" => post(tag_automod::rules::add), name = "tag_automod_rules",
        "/api/dashboard/guilds/{guild_id}/tag-automod/rules/{id}" => patch(tag_automod::rules::change).delete(tag_automod::rules::remove), name = "tag_automod_rule",
        "/api/dashboard/guilds/{guild_id}/tag-automod/events" => get(tag_automod::events::read), name = "tag_automod_events",
        "/api/dashboard/guilds/{guild_id}/raid-protection/reports" => get(raid_protection::reports::read), name = "raid_reports",
        "/api/dashboard/guilds/{guild_id}/raid-protection/reports/{id}/decision" => post(raid_protection::reports::decide), name = "raid_report_decision",
        "/api/dashboard/guilds/{guild_id}/raid-protection/invite-requests" => get(raid_protection::invite_requests::read), name = "raid_invite_requests",
        "/api/dashboard/guilds/{guild_id}/raid-protection/spam/samples" => get(raid_protection::spam_samples::read), name = "raid_spam_samples",
        "/api/dashboard/guilds/{guild_id}/aegis" => get(forward_to_bot).patch(aegis::configure), name = "aegis",
        "/api/dashboard/guilds/{guild_id}/sanctions/deleted" => get(deleted_sanctions::read), name = "sanctions_deleted",
        "/api/dashboard/guilds/{guild_id}/sanctions/evidence-files/{file_id}/signed-url" => get(evidence_files::read_link), name = "sanction_evidence_link",
        "/api/dashboard/guilds/{guild_id}/sanctions/evidence-files/{file_id}" => delete(evidence_files::remove), name = "sanction_evidence_file",
        // Saving changes channels on Discord: the bot does it.
        "/api/dashboard/guilds/{guild_id}/channels-management" => get(management_settings::read).patch(forward_to_bot), name = "channels_management",
        "/api/dashboard/guilds/{guild_id}/channels-management/sticky" => get(sticky_messages::read).post(forward_to_bot), name = "sticky_messages",

        "/api/dashboard/guilds/{guild_id}/logs/event-configs" => get(discord_logs::read).put(forward_to_bot), name = "log_event_settings",

        "/api/dashboard/guilds/{guild_id}/verification" => get(security_verification::read).patch(forward_to_bot), name = "security_verification",
        "/api/dashboard/guilds/{guild_id}/nickname-moderation" => get(nickname_moderation::read).patch(forward_to_bot), name = "nickname_moderation",

        "/api/dashboard/guilds/{guild_id}/channel-links/invites" => get(channel_link_invites::read).post(forward_to_bot), name = "channel_link_invites",

        "/api/dashboard/guilds/{guild_id}/raid-protection" => get(raid_protection::settings::read).patch(forward_to_bot), name = "raid_protection",
        "/api/dashboard/guilds/{guild_id}/raid-protection/spam" => get(raid_protection::spam_settings::read).patch(forward_to_bot), name = "raid_spam_settings",

        // The bot compares every image posted against a catalogue it keeps in memory: it keeps the writes.
        "/api/dashboard/guilds/{guild_id}/raid-protection/jail/members" => get(raid_protection::jail::read_members), name = "jailed_members",
        "/api/dashboard/guilds/{guild_id}/raid-protection/vision" => get(raid_protection::vision::read), name = "vision",
        "/api/dashboard/guilds/{guild_id}/raid-protection/vision/blocks" => get(raid_protection::vision::read_blocks), name = "vision_blocks",
        "/api/dashboard/guilds/{guild_id}/raid-protection/vision/images" => get(raid_protection::vision::read_images).post(forward_to_bot), name = "vision_images",

        "/api/dashboard/guilds/{guild_id}/raid-protection/lineage/{user_id}" => get(raid_protection::invite_lineage::read), name = "invite_lineage",
    }
}
