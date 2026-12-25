//! The addresses this crate answers, under `/dashboard/{guild_id}/events/control/{event_id}`.
use runique::prelude::*;

use super::{
    change_event, clear_match, event_control, new_set, open_match, remove_registration, save_match,
    swap_seeds,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/events/control/{event_id}" => page(event_control), name = "server_event_control",
        "/dashboard/{guild_id}/events/control/{event_id}/{change}" => post(change_event), name = "server_event_change",
        "/dashboard/{guild_id}/events/control/{event_id}/seeds/{seed}" => post(swap_seeds), name = "server_event_seeds",
        "/dashboard/{guild_id}/events/control/{event_id}/registrations/{user_id}/delete" => post(remove_registration), name = "server_event_registration_removal",
        "/dashboard/{guild_id}/events/control/{event_id}/matches/{stage}/{round}/{position}" => page(open_match).post(save_match), name = "server_event_match",
        "/dashboard/{guild_id}/events/control/{event_id}/matches/{stage}/{round}/{position}/set" => page(new_set), name = "server_event_match_set",
        "/dashboard/{guild_id}/events/control/{event_id}/matches/{stage}/{round}/{position}/clear" => post(clear_match), name = "server_event_match_clearing",
    }
}
