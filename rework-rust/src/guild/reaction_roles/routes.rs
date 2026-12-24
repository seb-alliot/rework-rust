//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/reaction-roles`.
use runique::prelude::*;

use super::{menus, presets};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/reaction-roles" => get(menus::read).post(forward_to_bot), name = "reaction_roles",
        "/api/dashboard/guilds/{guild_id}/reaction-roles/presets/{key}" => get(presets::read), name = "reaction_role_preset",
    }
}
