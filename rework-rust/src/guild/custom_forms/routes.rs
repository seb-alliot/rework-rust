//! The addresses this crate answers.
use runique::prelude::*;

use super::{create, duplicate, public_form, read, read_one, submissions};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/custom-forms" => get(read).post(create), name = "custom_forms",
        // Changing or removing a form redraws the recruitment panels on Discord.
        "/api/dashboard/guilds/{guild_id}/custom-forms/{form_id}" => get(read_one).patch(forward_to_bot).delete(forward_to_bot), name = "custom_form",
        "/api/dashboard/guilds/{guild_id}/custom-forms/{form_id}/duplicate" => post(duplicate), name = "custom_form_copy",
        "/api/dashboard/guilds/{guild_id}/custom-forms/{form_id}/submissions" => get(submissions::read), name = "custom_form_submissions",
        // Sending an answer tells the staff on Discord: the bot keeps it.
        "/api/public/forms/{form_id}" => get(public_form::read_any), name = "public_form",
        "/api/public/custom-forms/{form_id}" => get(public_form::read_custom), name = "public_custom_form",
    }
}
