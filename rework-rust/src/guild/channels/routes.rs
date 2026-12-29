//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}`.
use runique::prelude::*;

use super::list;
use crate::{
    bridges::{channel_link_invites, channel_links},
    health::{alerts, channel_analysis, channel_health, moved_channels},
    management::{
        by_channel, channel_feature, management_settings, one_channel, open_temp_channels, pinned,
        temp_voice_statistics,
    },
    threads::{auto_threads, thread_panels},
};
use base_bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/channel-health" => get(channel_health::read), name = "channel_health",
        "/api/dashboard/guilds/{guild_id}/channel-health/analyse" => get(channel_analysis::read), name = "channel_analysis",
        "/api/dashboard/guilds/{guild_id}/channel-health/config" => put(channel_health::configure), name = "channel_health_config",
        "/api/dashboard/guilds/{guild_id}/channel-health/alerts/{alert_id}/resolve" => post(alerts::resolve), name = "channel_health_alert_resolve",
        "/api/dashboard/guilds/{guild_id}/channel-health/split" => post(moved_channels::split_sent), name = "channel_health_split",
        "/api/dashboard/guilds/{guild_id}/channel-health/archive" => post(moved_channels::archive_sent), name = "channel_health_archive",
        "/api/dashboard/guilds/{guild_id}/channel-health/archives/{channel_id}/restore" => post(moved_channels::restore_sent), name = "channel_health_archive_restore",
        "/api/dashboard/guilds/{guild_id}/auto-thread" => get(auto_threads::read).patch(auto_threads::saving::switch), name = "auto_thread",
        "/api/dashboard/guilds/{guild_id}/auto-thread/panels" => get(thread_panels::overview::read).post(thread_panels::add), name = "thread_panels",
        "/api/dashboard/guilds/{guild_id}/auto-thread/panels/{id}" => put(thread_panels::published::change).delete(thread_panels::published::remove), name = "thread_panel",
        "/api/dashboard/guilds/{guild_id}/auto-thread/panels/{id}/publish" => post(thread_panels::published::publish), name = "thread_panel_publish",
        "/api/dashboard/guilds/{guild_id}/auto-thread/configs" => get(auto_threads::read_configs).post(auto_threads::saving::add), name = "auto_thread_configs",
        "/api/dashboard/guilds/{guild_id}/auto-thread/configs/reorder" => post(auto_threads::reorder), name = "auto_thread_configs_reorder",
        "/api/dashboard/guilds/{guild_id}/auto-thread/configs/{id}" => delete(auto_threads::remove).put(auto_threads::saving::change), name = "auto_thread_config",
        "/api/dashboard/guilds/{guild_id}/auto-thread/configs/{id}/duplicate" => post(auto_threads::duplicate), name = "auto_thread_config_duplicate",
        // Saving changes channels on Discord: the bot does it.
        "/api/dashboard/guilds/{guild_id}/channels-management" => get(management_settings::read).patch(forward_to_bot), name = "channels_management",
        "/api/dashboard/guilds/{guild_id}/channels-management/by-channel" => get(by_channel::read), name = "channels_by_channel",
        "/api/dashboard/guilds/{guild_id}/channels-management/sticky" => get(pinned::read).post(pinned::change), name = "sticky_messages",
        "/api/dashboard/guilds/{guild_id}/channels-management/sticky/{channel_id}" => delete(pinned::remove), name = "sticky_message",
        "/api/dashboard/guilds/{guild_id}/channels-management/sticky/{channel_id}/repost" => post(pinned::repost), name = "sticky_message_repost",
        "/api/dashboard/guilds/{guild_id}/channels-management/by-channel/{channel_id}" => patch(channel_feature::change), name = "channel_feature",
        "/api/dashboard/guilds/{guild_id}/channels-management/channel/{channel_id}" => patch(one_channel::change).delete(one_channel::remove), name = "one_channel",
        "/api/dashboard/guilds/{guild_id}/channels-management/temp-voice/channels" => get(open_temp_channels::read), name = "open_temp_channels",
        "/api/dashboard/guilds/{guild_id}/channels-management/temp-voice/stats" => get(temp_voice_statistics::read), name = "temp_voice_statistics",
        "/api/dashboard/guilds/{guild_id}/channel-links" => get(channel_links::read), name = "channel_links",
        "/api/dashboard/guilds/{guild_id}/channel-links/other-guilds" => get(channel_links::read_other_servers), name = "channel_links_other_servers",
        "/api/dashboard/guilds/{guild_id}/channel-links/invites" => get(channel_link_invites::read).post(channel_link_invites::make), name = "channel_link_invites",
        "/api/dashboard/guilds/{guild_id}/channel-links/direct" => post(channel_links::opening::open), name = "channel_link_opening",
        "/api/dashboard/guilds/{guild_id}/channel-links/{group_id}" => patch(channel_links::changes::save).delete(channel_links::changes::remove), name = "channel_link",
        "/api/dashboard/guilds/{guild_id}/channel-links/{group_id}/invite" => post(channel_links::server_invitations::invite), name = "channel_link_server_invitation",
        "/api/dashboard/guilds/{guild_id}/channel-links/{group_id}/members" => post(channel_links::linked_channels::add), name = "channel_link_members",
        "/api/dashboard/guilds/{guild_id}/channel-links/{group_id}/members/{member_id}" => patch(channel_links::linked_channels::change).delete(channel_links::linked_channels::remove), name = "channel_link_member",
        "/api/dashboard/guilds/{guild_id}/channels" => get(list), name = "channels",
    }
}
