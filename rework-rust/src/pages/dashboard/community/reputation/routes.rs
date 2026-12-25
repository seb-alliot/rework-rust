//! The addresses this crate answers, under `/dashboard/{guild_id}/reputation`.
use runique::prelude::*;

use super::{
    adjust_points, new_tier, remove_vote, reputation, reset_everyone, reset_member, save_settings,
    save_tiers,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/reputation" => page(reputation), name = "server_reputation",
        "/dashboard/{guild_id}/reputation/{tab}" => page(reputation), name = "server_reputation_tab",
        "/dashboard/{guild_id}/reputation/adjustments" => post(adjust_points), name = "server_reputation_adjust",
        "/dashboard/{guild_id}/reputation/reset/everyone" => post(reset_everyone), name = "server_reputation_reset_everyone",
        "/dashboard/{guild_id}/reputation/reset/member" => post(reset_member), name = "server_reputation_reset_member",
        "/dashboard/{guild_id}/reputation/roles" => post(save_tiers), name = "server_reputation_save_tiers",
        "/dashboard/{guild_id}/reputation/roles/new" => page(new_tier), name = "server_reputation_new_tier",
        "/dashboard/{guild_id}/reputation/rules" => post(save_settings), name = "server_reputation_save_settings",
        "/dashboard/{guild_id}/reputation/votes/{vote_id}/remove" => post(remove_vote), name = "server_reputation_remove_vote",
    }
}
