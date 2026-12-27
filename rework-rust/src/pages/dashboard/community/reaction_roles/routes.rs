//! The addresses this crate answers, under `/dashboard/{guild_id}/reaction-roles`.
use runique::prelude::*;

use super::{
    change_menu, new_button, preview_rule, publish, reaction_roles, remove_rule, save_rule,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/reaction-roles" => page(reaction_roles), name = "server_reaction_roles",
        "/dashboard/{guild_id}/reaction-roles/activity" => post(save_rule), name = "server_activity_roles_save",
        "/dashboard/{guild_id}/reaction-roles/activity/preview" => post(preview_rule), name = "server_activity_roles_preview",
        "/dashboard/{guild_id}/reaction-roles/activity/{rule_id}/remove" => post(remove_rule), name = "server_activity_roles_remove",
        "/dashboard/{guild_id}/reaction-roles/buttons/new" => page(new_button), name = "server_reaction_roles_new_button",
        "/dashboard/{guild_id}/reaction-roles/menus/add" => post(publish), name = "server_reaction_roles_publish",
        "/dashboard/{guild_id}/reaction-roles/menus/{menu_id}/{deed}" => post(change_menu), name = "server_reaction_roles_change_menu",
    }
}
