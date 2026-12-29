//! The addresses this crate answers, under `/dashboard/{guild_id}/confessions`.
use runique::prelude::*;

use super::{confessions, post_panel, save_settings};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/confessions" => page(confessions), name = "server_confessions",
        "/dashboard/{guild_id}/confessions/{tab}" => page(confessions), name = "server_confessions_tab",
        "/dashboard/{guild_id}/confessions/settings/save" => post(save_settings), name = "server_confessions_save",
        "/dashboard/{guild_id}/confessions/settings/panel" => post(post_panel), name = "server_confessions_panel",
    }
}
