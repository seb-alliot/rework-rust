//! The addresses this crate answers, under `/dashboard/{guild_id}/fun`.
use runique::prelude::*;

use super::{
    add_riddle, change_riddle, fun, remove_riddle, restart, save_settings, switch_given_riddles,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/fun" => page(fun), name = "server_fun",
        "/dashboard/{guild_id}/fun/{tab}" => page(fun).post(save_settings), name = "server_fun_tab",
        "/dashboard/{guild_id}/fun/games/{game}/restart" => post(restart), name = "server_fun_game_restart",
        "/dashboard/{guild_id}/fun/given-riddles/{state}" => post(switch_given_riddles), name = "server_fun_given_riddles",
        "/dashboard/{guild_id}/fun/riddles/add" => post(add_riddle), name = "server_fun_add_riddle",
        "/dashboard/{guild_id}/fun/riddles/{riddle_id}/change" => post(change_riddle), name = "server_fun_change_riddle",
        "/dashboard/{guild_id}/fun/riddles/{riddle_id}/remove" => post(remove_riddle), name = "server_fun_remove_riddle",
    }
}
