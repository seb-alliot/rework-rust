//! `/api/dashboard/guilds/{guild_id}/simulation`, `…/tutoring` and
//! `…/testing-periods`: how the staff learns, by exercises and with a tutor.
use crate::{
    bot::relay::forward_to_bot,
    guild::{simulation, tutoring},
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/simulation" => get(simulation::read), name = "simulation",
        "/api/dashboard/guilds/{guild_id}/simulation/config" => patch(simulation::configure), name = "simulation_config",
        "/api/dashboard/guilds/{guild_id}/simulation/sessions" => get(simulation::sessions::read), name = "simulation_sessions",
        "/api/dashboard/guilds/{guild_id}/simulation/sessions/{session_id}" => get(simulation::sessions::read_one), name = "simulation_session",
        "/api/dashboard/guilds/{guild_id}/simulation/scenarios" => post(simulation::scenarios::create).patch(simulation::scenarios::validate), name = "simulation_scenarios",
        "/api/dashboard/guilds/{guild_id}/simulation/scenarios/{scenario_id}" => put(simulation::scenarios::change).delete(simulation::scenarios::remove), name = "simulation_scenario",
        // The tutorings themselves grant roles and write to boards: the bot keeps them.
        "/api/dashboard/guilds/{guild_id}/tutoring/config" => get(tutoring::settings::read).patch(tutoring::settings::configure), name = "tutoring_settings",
        "/api/dashboard/guilds/{guild_id}/tutoring/items" => get(tutoring::objectives::read).post(tutoring::objectives::write), name = "tutoring_objectives",
        "/api/dashboard/guilds/{guild_id}/tutoring/items/{item_id}" => delete(tutoring::objectives::remove), name = "tutoring_objective",
        "/api/dashboard/guilds/{guild_id}/tutoring/overview" => get(tutoring::overview::read), name = "tutoring_overview",
        "/api/dashboard/guilds/{guild_id}/tutoring/candidates" => get(tutoring::candidates::read), name = "tutoring_candidates",
        "/api/dashboard/guilds/{guild_id}/tutoring/apprentice-progress" => get(tutoring::ongoing_in_full::read_own), name = "tutoring_own_progress",
        "/api/dashboard/guilds/{guild_id}/tutoring/tutor-dashboard" => get(tutoring::ongoing_in_full::read_tutored), name = "tutoring_tutored",
        "/api/dashboard/guilds/{guild_id}/tutoring/periods/{period_id}" => get(tutoring::tutoring_sheet::read).patch(tutoring::tutoring_changes::change).delete(tutoring::tutoring_changes::remove), name = "tutoring_sheet",
        "/api/dashboard/guilds/{guild_id}/tutoring/periods/{period_id}/missions-board" => post(tutoring::tutoring_changes::open_missions), name = "tutoring_missions_board",
        "/api/dashboard/guilds/{guild_id}/tutoring/periods/{period_id}/logs" => post(tutoring::tutoring_changes::add_log), name = "tutoring_logbook",
        "/api/dashboard/guilds/{guild_id}/tutoring/periods/{period_id}/grants" => delete(tutoring::tutoring_changes::take_back_modules), name = "tutoring_unlocked_modules",
        // Opening a trial period tells Discord: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/testing-periods" => get(tutoring::trial_periods::read).post(forward_to_bot), name = "trial_periods",
    }
}
