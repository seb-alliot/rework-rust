//! `/api/dashboard/guilds/{guild_id}/recruitment`: the forms the candidates of
//! the staff answer, their candidatures and who may tutor them.
use crate::{
    bot::relay::forward_to_bot,
    guild::{recruitment, recruitment_forms},
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/recruitment/forms" => get(recruitment_forms::read).post(recruitment_forms::create), name = "recruitment_forms",
        "/api/dashboard/guilds/{guild_id}/recruitment/forms/templates" => get(recruitment_forms::read_templates), name = "recruitment_form_templates",
        "/api/dashboard/guilds/{guild_id}/recruitment/forms/{form_id}" => get(recruitment_forms::read_one).patch(recruitment_forms::change).delete(recruitment_forms::remove), name = "recruitment_form",
        "/api/dashboard/guilds/{guild_id}/recruitment/forms/{form_id}/regenerate-key" => post(recruitment_forms::api_keys::regenerate), name = "recruitment_form_new_key",
        "/api/dashboard/guilds/{guild_id}/recruitment/forms/{form_id}/script" => get(recruitment_forms::google_script::read), name = "recruitment_form_script",
        "/api/dashboard/guilds/{guild_id}/recruitment/forms/{form_id}/responses" => get(recruitment_forms::read_answers), name = "recruitment_form_answers",
        // Deciding on a candidature and writing a panel post on Discord: the bot keeps them.
        "/api/dashboard/guilds/{guild_id}/recruitment/candidatures" => get(recruitment::candidatures::read).post(forward_to_bot), name = "recruitment_candidatures",
        "/api/dashboard/guilds/{guild_id}/recruitment/candidatures/{candidature_id}" => patch(forward_to_bot).delete(recruitment::candidatures::remove), name = "recruitment_candidature",
        "/api/dashboard/guilds/{guild_id}/recruitment/panels" => get(recruitment::status_panels::read).post(forward_to_bot), name = "recruitment_panels",
        "/api/dashboard/guilds/{guild_id}/recruitment/tutors" => get(recruitment::eligible_tutors::read), name = "recruitment_tutors",
    }
}
