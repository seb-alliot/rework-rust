//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/raid-protection`.
use runique::prelude::*;

use super::{jail, reports, security_audit, settings, transparency};
use crate::{
    content::vision,
    invites::{invite_lineage, invite_requests},
    spam::{spam_samples, spam_settings},
};
use base_bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/raid-protection/audit" => get(security_audit::read), name = "raid_security_audit",
        "/api/dashboard/guilds/{guild_id}/raid-protection/reports" => get(reports::read), name = "raid_reports",
        "/api/dashboard/guilds/{guild_id}/raid-protection/invite-requests" => get(invite_requests::read), name = "raid_invite_requests",
        "/api/dashboard/guilds/{guild_id}/raid-protection/spam/samples" => get(spam_samples::read), name = "raid_spam_samples",
        "/api/dashboard/guilds/{guild_id}/raid-protection" => get(settings::read).patch(settings::configure), name = "raid_protection",
        "/api/dashboard/guilds/{guild_id}/raid-protection/transparency" => get(transparency::read).patch(transparency::configure), name = "raid_transparency",
        "/api/dashboard/guilds/{guild_id}/raid-protection/spam" => get(spam_settings::read), name = "raid_spam_settings",
        // The bot compares every image posted against a catalogue it keeps in memory: it keeps the writes.
        "/api/dashboard/guilds/{guild_id}/raid-protection/jail/members" => get(jail::read_members), name = "jailed_members",
        "/api/dashboard/guilds/{guild_id}/raid-protection/vision" => get(vision::read), name = "vision",
        "/api/dashboard/guilds/{guild_id}/raid-protection/vision/blocks" => get(vision::read_blocks), name = "vision_blocks",
        "/api/dashboard/guilds/{guild_id}/raid-protection/vision/images" => get(vision::read_images).post(forward_to_bot), name = "vision_images",
        "/api/dashboard/guilds/{guild_id}/raid-protection/lineage/{user_id}" => get(invite_lineage::read), name = "invite_lineage",
    }
}
