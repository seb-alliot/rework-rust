//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/confessions`.
use runique::prelude::*;

use super::{panel, read, settings_changes};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/confessions" => get(read), name = "confessions",
        "/api/dashboard/guilds/{guild_id}/confessions/config" => patch(settings_changes::save_settings), name = "confession_settings",
        "/api/dashboard/guilds/{guild_id}/confessions/panel" => post(panel::post_panel), name = "confession_panel",
    }
}
