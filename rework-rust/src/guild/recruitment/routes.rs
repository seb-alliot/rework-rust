//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/recruitment`.
use runique::prelude::*;

use super::{candidatures, eligible_tutors, status_panels};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        // Deciding on a candidature and writing a panel post on Discord: the bot keeps them.
        "/api/dashboard/guilds/{guild_id}/recruitment/candidatures" => get(candidatures::read).post(forward_to_bot), name = "recruitment_candidatures",
        "/api/dashboard/guilds/{guild_id}/recruitment/candidatures/{candidature_id}" => patch(forward_to_bot).delete(candidatures::remove), name = "recruitment_candidature",
        "/api/dashboard/guilds/{guild_id}/recruitment/panels" => get(status_panels::read).post(forward_to_bot), name = "recruitment_panels",
        "/api/dashboard/guilds/{guild_id}/recruitment/tutors" => get(eligible_tutors::read), name = "recruitment_tutors",
    }
}
