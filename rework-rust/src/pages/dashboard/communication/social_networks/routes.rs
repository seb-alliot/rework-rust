//! The addresses this crate answers, under `/dashboard/{guild_id}/social-networks`.
use runique::prelude::*;

use super::{save_follow, social_networks, unfollow};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/social-networks" => page(social_networks), name = "server_social_networks",
        "/dashboard/{guild_id}/social-networks/{tab}" => page(social_networks), name = "server_social_networks_tab",
        "/dashboard/{guild_id}/social-networks/{tab}/follows/save" => post(save_follow), name = "server_social_networks_save",
        "/dashboard/{guild_id}/social-networks/{tab}/follows/{follow_id}/remove" => post(unfollow), name = "server_social_networks_unfollow",
    }
}
