//! The addresses this crate answers, under `/dashboard/{guild_id}/security/anti-raid`.
use runique::prelude::*;

use super::{
    anti_raid, change_image, change_list, create_invitation, create_list, create_public_channel,
    create_shield_status, decide_invite, decide_report, judge_image, provision_jail,
    publish_shield_panel, quarantine_lineage, save_settings, save_transparency, set_shield_level,
    switch_emergency,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/security/anti-raid" => page(anti_raid).post(save_settings), name = "server_anti_raid",
        "/dashboard/{guild_id}/security/anti-raid/{tab}" => page(anti_raid).post(save_settings), name = "server_anti_raid_tab",
        "/dashboard/{guild_id}/security/anti-raid/shield/level" => post(set_shield_level), name = "server_anti_raid_shield_level",
        "/dashboard/{guild_id}/security/anti-raid/shield/panel" => post(publish_shield_panel), name = "server_anti_raid_shield_panel",
        "/dashboard/{guild_id}/security/anti-raid/shield/status" => post(create_shield_status), name = "server_anti_raid_shield_status",
        "/dashboard/{guild_id}/security/anti-raid/emergency/{control}" => post(switch_emergency), name = "server_anti_raid_emergency",
        "/dashboard/{guild_id}/security/anti-raid/jail/provision" => post(provision_jail), name = "server_anti_raid_jail_provision",
        "/dashboard/{guild_id}/security/anti-raid/transparency/settings" => post(save_transparency), name = "server_anti_raid_transparency",
        "/dashboard/{guild_id}/security/anti-raid/transparency/channel/{target}" => post(create_public_channel), name = "server_anti_raid_public_channel",
        "/dashboard/{guild_id}/security/anti-raid/invites/create" => post(create_invitation), name = "server_anti_raid_invitation",
        "/dashboard/{guild_id}/security/anti-raid/reports/{report_id}" => post(decide_report), name = "server_anti_raid_report",
        "/dashboard/{guild_id}/security/anti-raid/invite-requests/{request_id}" => post(decide_invite), name = "server_anti_raid_invite_request",
        "/dashboard/{guild_id}/security/anti-raid/lineage/{user_id}/quarantine" => post(quarantine_lineage), name = "server_anti_raid_quarantine",
        "/dashboard/{guild_id}/security/anti-raid/vision/reviews/{review_id}" => post(judge_image), name = "server_anti_raid_vision_review",
        "/dashboard/{guild_id}/security/anti-raid/vision/lists" => post(create_list), name = "server_anti_raid_vision_lists",
        "/dashboard/{guild_id}/security/anti-raid/vision/lists/{list_id}/{change}" => post(change_list), name = "server_anti_raid_vision_list",
        "/dashboard/{guild_id}/security/anti-raid/vision/images/{image_id}/{change}" => post(change_image), name = "server_anti_raid_vision_image",
    }
}
