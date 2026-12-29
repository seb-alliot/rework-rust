//! The addresses this crate answers.
use runique::prelude::*;

use super::{
    answered, change, create, duplicate, public_form, read, read_one, remove, submissions,
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/custom-forms" => get(read).post(create), name = "custom_forms",
        "/api/dashboard/guilds/{guild_id}/custom-forms/{form_id}" => get(read_one).patch(change).delete(remove), name = "custom_form",
        "/api/dashboard/guilds/{guild_id}/custom-forms/{form_id}/duplicate" => post(duplicate), name = "custom_form_copy",
        "/api/dashboard/guilds/{guild_id}/custom-forms/{form_id}/submissions" => get(submissions::read), name = "custom_form_submissions",
        "/api/public/forms/{form_id}" => get(public_form::read_any), name = "public_form",
        "/api/public/custom-forms/{form_id}" => get(public_form::read_custom), name = "public_custom_form",
        "/api/public/forms/{form_id}/submit" => post(answered::send_former), name = "public_form_answer",
        "/api/public/custom-forms/{form_id}/submit" => post(answered::send_custom), name = "public_custom_form_answer",
    }
}
