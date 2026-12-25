//! The addresses this crate answers, under `/dashboard/{guild_id}/channel-links`.
use runique::prelude::*;

use super::{
    add_member, change_member, invite, link_channels, linked_channels, remove, remove_member, save,
    switch,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/channel-links" => page(linked_channels).post(link_channels), name = "server_channel_links",
        "/dashboard/{guild_id}/channel-links/{link_id}" => post(save), name = "server_channel_link",
        "/dashboard/{guild_id}/channel-links/{link_id}/switch" => post(switch), name = "server_channel_link_switch",
        "/dashboard/{guild_id}/channel-links/{link_id}/remove" => post(remove), name = "server_channel_link_remove",
        "/dashboard/{guild_id}/channel-links/{link_id}/invite" => post(invite), name = "server_channel_link_invite",
        "/dashboard/{guild_id}/channel-links/{link_id}/members" => post(add_member), name = "server_channel_link_members",
        "/dashboard/{guild_id}/channel-links/{link_id}/members/{member_id}/remove" => post(remove_member), name = "server_channel_link_member_remove",
        "/dashboard/{guild_id}/channel-links/{link_id}/members/{member_id}/{setting}" => post(change_member), name = "server_channel_link_member",
    }
}
