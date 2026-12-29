//! The addresses this crate answers, under `/dashboard/{guild_id}/giveaways`.
use runique::prelude::*;

use super::{
    add_template, apply_saved, change_contest, change_entrant, change_template, giveaways, launch,
    new_bonus, remove_saved, remove_template, rename_saved, save_settings,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/giveaways" => page(giveaways), name = "server_giveaways",
        "/dashboard/{guild_id}/giveaways/{tab}" => page(giveaways), name = "server_giveaways_tab",
        "/dashboard/{guild_id}/giveaways/bonus/new" => page(new_bonus), name = "server_giveaways_new_bonus",
        "/dashboard/{guild_id}/giveaways/contests/launch" => post(launch), name = "server_giveaways_launch",
        "/dashboard/{guild_id}/giveaways/contests/{contest_id}/{deed}" => post(change_contest), name = "server_giveaways_change_contest",
        "/dashboard/{guild_id}/giveaways/contests/{contest_id}/entrants/{user_id}/{deed}" => post(change_entrant), name = "server_giveaways_change_entrant",
        "/dashboard/{guild_id}/giveaways/saved/{preset_id}/apply" => post(apply_saved), name = "server_giveaways_apply_saved",
        "/dashboard/{guild_id}/giveaways/saved/{preset_id}/remove" => post(remove_saved), name = "server_giveaways_remove_saved",
        "/dashboard/{guild_id}/giveaways/saved/{preset_id}/rename" => post(rename_saved), name = "server_giveaways_rename_saved",
        "/dashboard/{guild_id}/giveaways/settings/save" => post(save_settings), name = "server_giveaways_save_settings",
        "/dashboard/{guild_id}/giveaways/templates/add" => post(add_template), name = "server_giveaways_add_template",
        "/dashboard/{guild_id}/giveaways/templates/{template_id}/change" => post(change_template), name = "server_giveaways_change_template",
        "/dashboard/{guild_id}/giveaways/templates/{template_id}/remove" => post(remove_template), name = "server_giveaways_remove_template",
    }
}
