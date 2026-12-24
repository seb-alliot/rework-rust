//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/recruitment/forms`.
use runique::prelude::*;

use super::{
    api_keys, change, create, google_script, read, read_answers, read_one, read_templates, remove,
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/recruitment/forms" => get(read).post(create), name = "recruitment_forms",
        "/api/dashboard/guilds/{guild_id}/recruitment/forms/templates" => get(read_templates), name = "recruitment_form_templates",
        "/api/dashboard/guilds/{guild_id}/recruitment/forms/{form_id}" => get(read_one).patch(change).delete(remove), name = "recruitment_form",
        "/api/dashboard/guilds/{guild_id}/recruitment/forms/{form_id}/regenerate-key" => post(api_keys::regenerate), name = "recruitment_form_new_key",
        "/api/dashboard/guilds/{guild_id}/recruitment/forms/{form_id}/script" => get(google_script::read), name = "recruitment_form_script",
        "/api/dashboard/guilds/{guild_id}/recruitment/forms/{form_id}/responses" => get(read_answers), name = "recruitment_form_answers",
    }
}
