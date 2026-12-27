//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}`.
use runique::prelude::*;

use super::list;
use crate::{
    bridges::{channel_link_invites, channel_links},
    health::{channel_analysis, channel_health},
    management::{by_channel, management_settings, sticky_messages, temp_voice_statistics},
    threads::{auto_threads, thread_panels},
};
use base_bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/channel-health" => get(channel_health::read), name = "channel_health",
        "/api/dashboard/guilds/{guild_id}/channel-health/analyse" => get(channel_analysis::read), name = "channel_analysis",
        "/api/dashboard/guilds/{guild_id}/channel-health/config" => put(channel_health::configure), name = "channel_health_config",
        // Applying an alert splits or archives the channel on Discord: the bot does it.
        "/api/dashboard/guilds/{guild_id}/channel-health/alerts/{alert_id}/resolve" => post(forward_to_bot), name = "channel_health_alert_resolve",
        "/api/dashboard/guilds/{guild_id}/auto-thread" => get(auto_threads::read).patch(forward_to_bot), name = "auto_thread",
        // Listing the panels names the tags of the forums: the bot does it.
        "/api/dashboard/guilds/{guild_id}/auto-thread/panels" => get(thread_panels::overview::read).post(thread_panels::add), name = "thread_panels",
        "/api/dashboard/guilds/{guild_id}/auto-thread/configs" => get(auto_threads::read_configs).post(forward_to_bot), name = "auto_thread_configs",
        "/api/dashboard/guilds/{guild_id}/auto-thread/configs/reorder" => post(auto_threads::reorder), name = "auto_thread_configs_reorder",
        "/api/dashboard/guilds/{guild_id}/auto-thread/configs/{id}" => delete(auto_threads::remove).put(forward_to_bot), name = "auto_thread_config",
        "/api/dashboard/guilds/{guild_id}/auto-thread/configs/{id}/duplicate" => post(auto_threads::duplicate), name = "auto_thread_config_duplicate",
        // Saving changes channels on Discord: the bot does it.
        "/api/dashboard/guilds/{guild_id}/channels-management" => get(management_settings::read).patch(forward_to_bot), name = "channels_management",
        "/api/dashboard/guilds/{guild_id}/channels-management/by-channel" => get(by_channel::read), name = "channels_by_channel",
        "/api/dashboard/guilds/{guild_id}/channels-management/sticky" => get(sticky_messages::read).post(forward_to_bot), name = "sticky_messages",
        "/api/dashboard/guilds/{guild_id}/channels-management/temp-voice/stats" => get(temp_voice_statistics::read), name = "temp_voice_statistics",
        "/api/dashboard/guilds/{guild_id}/channel-links" => get(channel_links::read), name = "channel_links",
        "/api/dashboard/guilds/{guild_id}/channel-links/other-guilds" => get(channel_links::read_other_servers), name = "channel_links_other_servers",
        "/api/dashboard/guilds/{guild_id}/channel-links/invites" => get(channel_link_invites::read).post(forward_to_bot), name = "channel_link_invites",
        "/api/dashboard/guilds/{guild_id}/channels" => get(list), name = "channels",
    }
}
