//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/birthdays`.
use runique::prelude::*;

use super::{read, settings_changes};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/birthdays" => get(read), name = "birthdays",
        "/api/dashboard/guilds/{guild_id}/birthdays/config" => patch(settings_changes::save_settings), name = "birthday_settings",
    }
}
