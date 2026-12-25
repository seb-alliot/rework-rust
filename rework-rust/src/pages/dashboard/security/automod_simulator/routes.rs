//! The addresses this crate answers, under `/dashboard/{guild_id}/security/filters/simulator`.
use runique::prelude::*;

use super::{apply_rule, automod_simulator, simulate};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/security/filters/simulator" => page(automod_simulator).post(simulate), name = "server_automod_simulator",
        "/dashboard/{guild_id}/security/filters/simulator/settings" => post(apply_rule), name = "server_automod_simulator_settings",
    }
}
