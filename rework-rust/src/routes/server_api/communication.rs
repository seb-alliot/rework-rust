//! `/api/dashboard/guilds/{guild_id}/welcome-experiments`: the A/B tests of
//! the welcome.
use crate::guild::welcome_experiments;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/welcome-experiments" => get(welcome_experiments::read).post(welcome_experiments::create), name = "welcome_experiments",
        "/api/dashboard/guilds/{guild_id}/welcome-experiments/{experiment_id}" => patch(welcome_experiments::change).delete(welcome_experiments::remove), name = "welcome_experiment",
        "/api/dashboard/guilds/{guild_id}/welcome-experiments/{experiment_id}/results" => get(welcome_experiments::read_results), name = "welcome_experiment_results",
        "/api/dashboard/guilds/{guild_id}/welcome-experiments/{experiment_id}/start" => post(welcome_experiments::start), name = "welcome_experiment_start",
        "/api/dashboard/guilds/{guild_id}/welcome-experiments/{experiment_id}/stop" => post(welcome_experiments::stop), name = "welcome_experiment_stop",
        "/api/dashboard/guilds/{guild_id}/welcome-experiments/{experiment_id}/ship" => post(welcome_experiments::ship), name = "welcome_experiment_ship",
    }
}
