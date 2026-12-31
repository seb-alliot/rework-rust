//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/reaction-roles`.
use runique::prelude::*;

use super::{menus, presets, writes};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/reaction-roles" => get(menus::read).post(writes::add), name = "reaction_roles",
        "/api/dashboard/guilds/{guild_id}/reaction-roles/presets/{key}" => get(presets::read), name = "reaction_role_preset",
        "/api/dashboard/guilds/{guild_id}/reaction-roles/{menu_id}" => patch(writes::configure).delete(writes::delete), name = "reaction_role_menu",
        "/api/dashboard/guilds/{guild_id}/reaction-roles/{menu_id}/republish" => post(writes::publish_again), name = "reaction_role_menu_again",
    }
}
