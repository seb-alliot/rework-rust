//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/simulation`.
use runique::prelude::*;

use super::{configure, read, scenarios, sessions};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/simulation" => get(read), name = "simulation",
        "/api/dashboard/guilds/{guild_id}/simulation/config" => patch(configure), name = "simulation_config",
        "/api/dashboard/guilds/{guild_id}/simulation/sessions" => get(sessions::read), name = "simulation_sessions",
        "/api/dashboard/guilds/{guild_id}/simulation/sessions/{session_id}" => get(sessions::read_one), name = "simulation_session",
        "/api/dashboard/guilds/{guild_id}/simulation/scenarios" => post(scenarios::create).patch(scenarios::validate), name = "simulation_scenarios",
        "/api/dashboard/guilds/{guild_id}/simulation/scenarios/{scenario_id}" => put(scenarios::change).delete(scenarios::remove), name = "simulation_scenario",
    }
}
