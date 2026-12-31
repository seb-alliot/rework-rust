//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/raid-protection`.
use runique::prelude::*;

use super::{
    emergency, incidents, jail, reports, role_hierarchy, security_audit, settings, shield,
    transparency, transparency_channel,
};
use crate::{
    content::{file_rules, vision},
    invites::{invite_lineage, invite_requests, new_invitation, quarantine, request_decisions},
    spam::{sample_decisions, spam_samples, spam_settings},
};
use base_bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/raid-protection/audit" => get(security_audit::read), name = "raid_security_audit",
        "/api/dashboard/guilds/{guild_id}/raid-protection/audit/fix" => post(security_audit::fixes::send), name = "raid_audit_fix",
        "/api/dashboard/guilds/{guild_id}/raid-protection/audit/fix-all" => post(security_audit::fixes::send_all), name = "raid_audit_fix_all",
        "/api/dashboard/guilds/{guild_id}/raid-protection/hierarchy" => get(role_hierarchy::read), name = "raid_role_hierarchy",
        "/api/dashboard/guilds/{guild_id}/raid-protection/reports" => get(reports::read), name = "raid_reports",
        "/api/dashboard/guilds/{guild_id}/raid-protection/reports/{report_id}/decision" => post(incidents::send), name = "raid_report_decision",
        "/api/dashboard/guilds/{guild_id}/raid-protection/invites" => post(new_invitation::send), name = "raid_new_invitation",
        "/api/dashboard/guilds/{guild_id}/raid-protection/invite-requests" => get(invite_requests::read), name = "raid_invite_requests",
        "/api/dashboard/guilds/{guild_id}/raid-protection/invite-requests/{request_id}/decision" => post(request_decisions::send), name = "raid_invite_request_decision",
        "/api/dashboard/guilds/{guild_id}/raid-protection/spam/samples" => get(spam_samples::read), name = "raid_spam_samples",
        "/api/dashboard/guilds/{guild_id}/raid-protection/spam/samples/{sample_id}/decision" => post(sample_decisions::send), name = "raid_spam_decision",
        "/api/dashboard/guilds/{guild_id}/raid-protection" => get(settings::read).patch(settings::configure), name = "raid_protection",
        "/api/dashboard/guilds/{guild_id}/raid-protection/other-servers" => post(settings::other_servers::send), name = "raid_other_servers",
        "/api/dashboard/guilds/{guild_id}/raid-protection/file-rules" => get(file_rules::read).post(file_rules::send), name = "raid_file_rules",
        "/api/dashboard/guilds/{guild_id}/raid-protection/file-rules/{rule_id}" => delete(file_rules::send_removal), name = "raid_file_rule",
        "/api/dashboard/guilds/{guild_id}/raid-protection/shield" => post(shield::send_level), name = "raid_shield",
        "/api/dashboard/guilds/{guild_id}/raid-protection/shield/panel" => post(shield::send_panel), name = "raid_shield_panel",
        "/api/dashboard/guilds/{guild_id}/raid-protection/shield/status" => post(shield::send_status), name = "raid_shield_status",
        "/api/dashboard/guilds/{guild_id}/raid-protection/raidmode" => post(emergency::send_raid_mode), name = "raid_mode",
        "/api/dashboard/guilds/{guild_id}/raid-protection/joinlock" => post(emergency::send_arrivals_lock), name = "raid_arrivals_lock",
        "/api/dashboard/guilds/{guild_id}/raid-protection/dmlock" => post(emergency::send_messages_lock), name = "raid_messages_lock",
        "/api/dashboard/guilds/{guild_id}/raid-protection/invite-emergency" => post(emergency::send_invite_emergency), name = "raid_invite_emergency",
        "/api/dashboard/guilds/{guild_id}/raid-protection/transparency" => get(transparency::read).patch(transparency::configure), name = "raid_transparency",
        "/api/dashboard/guilds/{guild_id}/raid-protection/transparency/channel" => post(transparency_channel::send), name = "raid_transparency_channel",
        "/api/dashboard/guilds/{guild_id}/raid-protection/spam" => get(spam_settings::read).patch(spam_settings::configure), name = "raid_spam_settings",
        // The bot compares every image posted against a catalogue it keeps in memory: it keeps the writes.
        "/api/dashboard/guilds/{guild_id}/raid-protection/jail/members" => get(jail::read_members), name = "jailed_members",
        "/api/dashboard/guilds/{guild_id}/raid-protection/jail/provision" => post(jail::send_set_up), name = "jail_set_up",
        "/api/dashboard/guilds/{guild_id}/raid-protection/vision/reviews/{review_id}" => post(vision::handling::review_decisions::send), name = "vision_review_decision",
        "/api/dashboard/guilds/{guild_id}/raid-protection/vision" => get(vision::read), name = "vision",
        "/api/dashboard/guilds/{guild_id}/raid-protection/vision/blocks" => get(vision::read_blocks), name = "vision_blocks",
        "/api/dashboard/guilds/{guild_id}/raid-protection/vision/images" => get(vision::read_images).post(forward_to_bot), name = "vision_images",
        "/api/dashboard/guilds/{guild_id}/raid-protection/lineage/{user_id}" => get(invite_lineage::read), name = "invite_lineage",
        "/api/dashboard/guilds/{guild_id}/raid-protection/lineage/{user_id}/quarantine" => post(quarantine::send), name = "lineage_quarantine",
    }
}
