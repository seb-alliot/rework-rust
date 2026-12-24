//! The other servers and tools tied to this one: `pages/dashboard/integrations/`.
use super::page;
use crate::pages::dashboard::integrations::{
    linked_channels, outgoing_webhooks, server_network, staff_servers,
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/network" => page(server_network::network).post(server_network::found), name = "server_network",
        "/dashboard/{guild_id}/network/guilds" => post(server_network::attach), name = "server_network_guilds",
        "/dashboard/{guild_id}/network/guilds/{target_guild_id}/remove" => post(server_network::remove), name = "server_network_guild_remove",
        "/dashboard/{guild_id}/channel-links" => page(linked_channels::linked_channels).post(linked_channels::tie), name = "server_channel_links",
        "/dashboard/{guild_id}/channel-links/{link_id}" => post(linked_channels::save), name = "server_channel_link",
        "/dashboard/{guild_id}/channel-links/{link_id}/switch" => post(linked_channels::switch), name = "server_channel_link_switch",
        "/dashboard/{guild_id}/channel-links/{link_id}/remove" => post(linked_channels::remove), name = "server_channel_link_remove",
        "/dashboard/{guild_id}/channel-links/{link_id}/invite" => post(linked_channels::invite), name = "server_channel_link_invite",
        "/dashboard/{guild_id}/channel-links/{link_id}/members" => post(linked_channels::add_member), name = "server_channel_link_members",
        "/dashboard/{guild_id}/channel-links/{link_id}/members/{member_id}/remove" => post(linked_channels::remove_member), name = "server_channel_link_member_remove",
        "/dashboard/{guild_id}/channel-links/{link_id}/members/{member_id}/{setting}" => post(linked_channels::change_member), name = "server_channel_link_member",
        "/dashboard/{guild_id}/staff-server" => page(staff_servers::staff_server).post(staff_servers::tie), name = "server_staff_server",
        "/dashboard/{guild_id}/staff-server/{link_id}/mappings" => post(staff_servers::add_mapping), name = "server_staff_server_mappings",
        "/dashboard/{guild_id}/staff-server/{link_id}/mappings/{mapping_id}/remove" => post(staff_servers::remove_mapping), name = "server_staff_server_mapping_remove",
        "/dashboard/{guild_id}/staff-server/{link_id}/remove" => post(staff_servers::remove_link), name = "server_staff_server_remove",
        "/dashboard/{guild_id}/staff-server/{link_id}/settings/{setting}" => post(staff_servers::change_setting), name = "server_staff_server_setting",
        "/dashboard/{guild_id}/staff-server/{link_id}/sync" => post(staff_servers::sync_roles), name = "server_staff_server_sync",
        "/dashboard/{guild_id}/webhooks" => page(outgoing_webhooks::webhooks).post(outgoing_webhooks::create), name = "server_webhooks",
        "/dashboard/{guild_id}/webhooks/{webhook_id}" => page(outgoing_webhooks::webhooks).post(outgoing_webhooks::save), name = "server_webhook",
        "/dashboard/{guild_id}/webhooks/{webhook_id}/deliveries/{delivery_id}/redeliver" => post(outgoing_webhooks::send_again), name = "server_webhook_redeliver",
        "/dashboard/{guild_id}/webhooks/{webhook_id}/remove" => post(outgoing_webhooks::remove), name = "server_webhook_remove",
        "/dashboard/{guild_id}/webhooks/{webhook_id}/secret" => post(outgoing_webhooks::reveal), name = "server_webhook_secret",
        "/dashboard/{guild_id}/webhooks/{webhook_id}/secret/rotate" => post(outgoing_webhooks::rotate), name = "server_webhook_secret_rotate",
        "/dashboard/{guild_id}/webhooks/{webhook_id}/switch" => post(outgoing_webhooks::switch), name = "server_webhook_switch",
        "/dashboard/{guild_id}/webhooks/{webhook_id}/test" => post(outgoing_webhooks::test), name = "server_webhook_test",
    }
}
