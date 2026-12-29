//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/birthdays`.
use runique::prelude::*;

use super::{on_discord, read, settings_changes};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/birthdays" => get(read), name = "birthdays",
        "/api/dashboard/guilds/{guild_id}/birthdays/config" => patch(settings_changes::save_settings), name = "birthday_settings",
        "/api/dashboard/guilds/{guild_id}/birthdays/test" => post(on_discord::try_announcement), name = "birthday_try",
        "/api/dashboard/guilds/{guild_id}/birthdays/panel" => post(on_discord::post_panel), name = "birthday_panel",
        "/api/dashboard/guilds/{guild_id}/birthdays/role" => post(on_discord::create_role), name = "birthday_role",
    }
}
