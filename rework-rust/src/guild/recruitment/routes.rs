//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/recruitment`.
use runique::prelude::*;

use super::{
    candidatures, decisions, eligible_tutors, panel_changes, received, settings, status_panels,
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/recruitment/candidatures" => get(candidatures::read).post(received::receive), name = "recruitment_candidatures",
        "/api/dashboard/guilds/{guild_id}/recruitment/candidatures/{candidature_id}" => patch(decisions::decide).delete(candidatures::remove), name = "recruitment_candidature",
        "/api/dashboard/guilds/{guild_id}/recruitment/panels" => get(status_panels::read).post(panel_changes::add), name = "recruitment_panels",
        "/api/dashboard/guilds/{guild_id}/recruitment/panels/{panel_id}" => patch(panel_changes::change).delete(panel_changes::remove), name = "recruitment_panel",
        "/api/dashboard/guilds/{guild_id}/recruitment/config" => patch(settings::save_settings), name = "recruitment_settings",
        "/api/dashboard/guilds/{guild_id}/recruitment/tutors" => get(eligible_tutors::read), name = "recruitment_tutors",
    }
}
