//! The addresses this crate answers, under `/dashboard/{guild_id}/rpg`.
use runique::prelude::*;

use super::{lines, rpg, writes};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/rpg" => page(rpg), name = "server_rpg",
        "/dashboard/{guild_id}/rpg/{tab}" => page(rpg), name = "server_rpg_tab",
        "/dashboard/{guild_id}/rpg/{what}/line" => page(lines::line), name = "server_rpg_new_line",
        "/dashboard/{guild_id}/rpg/{what}/save" => post(writes::save), name = "server_rpg_object_save",
        "/dashboard/{guild_id}/rpg/{what}/{id}/{deed}" => post(writes::run_line_button), name = "server_rpg_object_action",
        "/dashboard/{guild_id}/rpg/guilds/{id}/save" => post(writes::save_guild), name = "server_rpg_save_guild",
        "/dashboard/{guild_id}/rpg/guilds/{id}/members/{user_id}/remove" => post(writes::remove_from_guild), name = "server_rpg_remove_from_guild",
        "/dashboard/{guild_id}/rpg/fish-rewards/{id}/save" => post(writes::save_book_reward), name = "server_rpg_save_book_reward",
        "/dashboard/{guild_id}/rpg/titles/{id}/owners" => post(writes::give_title), name = "server_rpg_give_title",
        "/dashboard/{guild_id}/rpg/titles/{id}/owners/{user_id}/revoke" => post(writes::take_title_back), name = "server_rpg_take_title_back",
        "/dashboard/{guild_id}/rpg/monsters/import" => post(writes::import_bestiary), name = "server_rpg_import_bestiary",
        "/dashboard/{guild_id}/rpg/monsters/difficulty/{scope}" => post(writes::change_difficulty), name = "server_rpg_change_difficulty",
        "/dashboard/{guild_id}/rpg/tower/season" => post(writes::start_season), name = "server_rpg_start_season",
    }
}
