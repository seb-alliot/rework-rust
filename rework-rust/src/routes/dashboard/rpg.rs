//! The adventure of the members: `pages/dashboard/economy/rpg/`.
use super::page;
use crate::pages::dashboard::economy;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/rpg" => page(economy::rpg::rpg), name = "server_rpg",
        "/dashboard/{guild_id}/rpg/{tab}" => page(economy::rpg::rpg), name = "server_rpg_tab",
        "/dashboard/{guild_id}/rpg/{what}/line" => page(economy::rpg::lines::line), name = "server_rpg_line",
        "/dashboard/{guild_id}/rpg/{what}/save" => post(economy::rpg::writes::save), name = "server_rpg_save",
        "/dashboard/{guild_id}/rpg/{what}/{id}/{deed}" => post(economy::rpg::writes::act), name = "server_rpg_act",
        "/dashboard/{guild_id}/rpg/guilds/{id}/save" => post(economy::rpg::writes::save_guild), name = "server_rpg_save_guild",
        "/dashboard/{guild_id}/rpg/guilds/{id}/members/{user_id}/remove" => post(economy::rpg::writes::remove_from_guild), name = "server_rpg_remove_from_guild",
        "/dashboard/{guild_id}/rpg/fish-rewards/{id}/save" => post(economy::rpg::writes::save_book_reward), name = "server_rpg_save_book_reward",
        "/dashboard/{guild_id}/rpg/titles/{id}/owners" => post(economy::rpg::writes::give_title), name = "server_rpg_give_title",
        "/dashboard/{guild_id}/rpg/titles/{id}/owners/{user_id}/revoke" => post(economy::rpg::writes::take_title_back), name = "server_rpg_take_title_back",
        "/dashboard/{guild_id}/rpg/monsters/import" => post(economy::rpg::writes::import_bestiary), name = "server_rpg_import_bestiary",
        "/dashboard/{guild_id}/rpg/monsters/difficulty/{scope}" => post(economy::rpg::writes::change_difficulty), name = "server_rpg_change_difficulty",
        "/dashboard/{guild_id}/rpg/tower/season" => post(economy::rpg::writes::start_season), name = "server_rpg_start_season",
    }
}
