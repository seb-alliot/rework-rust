//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/welcome-experiments`.
use runique::prelude::*;

use super::{change, create, read, read_results, remove, ship, start, stop};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/welcome-experiments" => get(read).post(create), name = "welcome_experiments",
        "/api/dashboard/guilds/{guild_id}/welcome-experiments/{experiment_id}" => patch(change).delete(remove), name = "welcome_experiment",
        "/api/dashboard/guilds/{guild_id}/welcome-experiments/{experiment_id}/results" => get(read_results), name = "welcome_experiment_results",
        "/api/dashboard/guilds/{guild_id}/welcome-experiments/{experiment_id}/start" => post(start), name = "welcome_experiment_start",
        "/api/dashboard/guilds/{guild_id}/welcome-experiments/{experiment_id}/stop" => post(stop), name = "welcome_experiment_stop",
        "/api/dashboard/guilds/{guild_id}/welcome-experiments/{experiment_id}/ship" => post(ship), name = "welcome_experiment_ship",
    }
}
