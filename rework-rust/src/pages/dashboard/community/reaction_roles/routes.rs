//! The addresses this crate answers, under `/dashboard/{guild_id}/reaction-roles`.
use runique::prelude::*;

use super::{change_menu, new_button, publish, reaction_roles};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/reaction-roles" => page(reaction_roles), name = "server_reaction_roles",
        "/dashboard/{guild_id}/reaction-roles/buttons/new" => page(new_button), name = "server_reaction_roles_new_button",
        "/dashboard/{guild_id}/reaction-roles/menus/add" => post(publish), name = "server_reaction_roles_publish",
        "/dashboard/{guild_id}/reaction-roles/menus/{menu_id}/{deed}" => post(change_menu), name = "server_reaction_roles_change_menu",
    }
}
