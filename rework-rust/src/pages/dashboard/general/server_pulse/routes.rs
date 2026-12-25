//! The addresses this crate answers, under `/dashboard/{guild_id}/pulse`.
use runique::prelude::*;

use super::{pulse, writes};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/pulse" => page(pulse), name = "server_pulse",
        "/dashboard/{guild_id}/pulse/{tab}" => page(pulse), name = "server_pulse_tab",
        "/dashboard/{guild_id}/pulse/recompute" => post(writes::recompute), name = "server_pulse_recompute",
        "/dashboard/{guild_id}/pulse/watch" => post(writes::watch), name = "server_pulse_watch",
    }
}
