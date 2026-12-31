//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}`.
use runique::prelude::*;

use super::{
    candidates, objectives, ongoing_in_full, overview, settings, trial_periods, trial_writes,
    tutoring_changes, tutoring_sheet, tutoring_steps,
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/tutoring/config" => get(settings::read).patch(settings::configure), name = "tutoring_settings",
        "/api/dashboard/guilds/{guild_id}/tutoring/items" => get(objectives::read).post(objectives::save_objective), name = "tutoring_objectives",
        "/api/dashboard/guilds/{guild_id}/tutoring/items/{item_id}" => delete(objectives::remove), name = "tutoring_objective",
        "/api/dashboard/guilds/{guild_id}/tutoring/overview" => get(overview::read), name = "tutoring_overview",
        "/api/dashboard/guilds/{guild_id}/tutoring/candidates" => get(candidates::read), name = "tutoring_candidates",
        "/api/dashboard/guilds/{guild_id}/tutoring/apprentice-progress" => get(ongoing_in_full::read_own), name = "tutoring_own_progress",
        "/api/dashboard/guilds/{guild_id}/tutoring/tutor-dashboard" => get(ongoing_in_full::read_tutored), name = "tutoring_tutored",
        "/api/dashboard/guilds/{guild_id}/tutoring/periods" => post(tutoring_steps::create), name = "tutoring_opening",
        "/api/dashboard/guilds/{guild_id}/tutoring/periods/{period_id}/objectives/{item_id}" => put(tutoring_steps::note_objective), name = "tutoring_objective_reached",
        "/api/dashboard/guilds/{guild_id}/tutoring/periods/{period_id}/reports" => post(tutoring_steps::add_report), name = "tutoring_reports",
        "/api/dashboard/guilds/{guild_id}/tutoring/periods/{period_id}/decision" => post(tutoring_steps::decide), name = "tutoring_decision",
        "/api/dashboard/guilds/{guild_id}/tutoring/periods/{period_id}" => get(tutoring_sheet::read).patch(tutoring_changes::change).delete(tutoring_changes::remove), name = "tutoring_sheet",
        "/api/dashboard/guilds/{guild_id}/tutoring/periods/{period_id}/missions-board" => post(tutoring_changes::open_missions), name = "tutoring_missions_board",
        "/api/dashboard/guilds/{guild_id}/tutoring/periods/{period_id}/logs" => post(tutoring_changes::add_log), name = "tutoring_logbook",
        "/api/dashboard/guilds/{guild_id}/tutoring/periods/{period_id}/grants" => delete(tutoring_changes::take_back_modules), name = "tutoring_unlocked_modules",
        "/api/dashboard/guilds/{guild_id}/testing-periods" => get(trial_periods::read).post(trial_writes::open), name = "trial_periods",
        "/api/dashboard/guilds/{guild_id}/testing-periods/{period_id}" => patch(trial_writes::end), name = "trial_period",
        "/api/dashboard/guilds/{guild_id}/mentor-reports" => post(trial_writes::report), name = "mentor_reports",
    }
}
