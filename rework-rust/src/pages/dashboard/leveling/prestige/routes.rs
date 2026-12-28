//! The addresses this crate answers, under `/dashboard/{guild_id}/prestige`.
use runique::prelude::*;

use super::{
    adjust_points, cancel_event, change_roles, create_channel, link_role, prestige, preview_decay,
    read_sync, save, save_place, save_switches, show_population,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/prestige" => page(prestige).post(save), name = "server_prestige",
        "/dashboard/{guild_id}/prestige/{tab}" => page(prestige).post(save), name = "server_prestige_tab",
        "/dashboard/{guild_id}/prestige/annonces/channel" => post(create_channel), name = "server_prestige_announce_channel",
        "/dashboard/{guild_id}/prestige/annonces/place" => post(save_place), name = "server_prestige_announce_place",
        "/dashboard/{guild_id}/prestige/classement/{user_id}/adjust" => post(adjust_points), name = "server_prestige_adjust",
        "/dashboard/{guild_id}/prestige/echelle/decay-preview" => page(preview_decay), name = "server_prestige_decay",
        "/dashboard/{guild_id}/prestige/echelle/population" => page(show_population), name = "server_prestige_population",
        "/dashboard/{guild_id}/prestige/echelle/roles/{tier_key}" => post(link_role), name = "server_prestige_tier_role",
        "/dashboard/{guild_id}/prestige/echelle/switches" => post(save_switches), name = "server_prestige_role_switches",
        "/dashboard/{guild_id}/prestige/echelle/sync-progress" => page(read_sync), name = "server_prestige_role_sync",
        "/dashboard/{guild_id}/prestige/echelle/{deed}" => post(change_roles), name = "server_prestige_roles",
        "/dashboard/{guild_id}/prestige/evenements/{event_id}/cancel" => post(cancel_event), name = "server_prestige_event_cancel",
    }
}
