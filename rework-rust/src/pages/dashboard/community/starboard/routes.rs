//! The addresses this crate answers, under `/dashboard/{guild_id}/starboard`.
use runique::prelude::*;

use super::{change_entry, exclude_author, new_threshold, new_tier, save_settings, starboard};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/starboard" => page(starboard), name = "server_starboard",
        "/dashboard/{guild_id}/starboard/{tab}" => page(starboard), name = "server_starboard_tab",
        "/dashboard/{guild_id}/starboard/entries/{entry_id}/{deed}" => post(change_entry), name = "server_starboard_change_entry",
        "/dashboard/{guild_id}/starboard/excluded/{user_id}" => post(exclude_author), name = "server_starboard_exclude_author",
        "/dashboard/{guild_id}/starboard/roles/new" => page(new_tier), name = "server_starboard_new_tier",
        "/dashboard/{guild_id}/starboard/rules" => post(save_settings), name = "server_starboard_save_settings",
        "/dashboard/{guild_id}/starboard/thresholds/new" => page(new_threshold), name = "server_starboard_new_threshold",
    }
}
