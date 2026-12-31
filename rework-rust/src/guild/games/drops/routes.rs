//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/drops`.
use runique::prelude::*;

use super::{history, settings, settings_changes, winners};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/drops" => get(settings::read).put(settings_changes::save_settings), name = "drops",
        "/api/dashboard/guilds/{guild_id}/drops/{kind}" => put(settings_changes::write_kind), name = "drop_kind",
        "/api/dashboard/guilds/{guild_id}/drops/history" => get(history::read), name = "drop_history",
        "/api/dashboard/guilds/{guild_id}/drops/history/{drop_id}" => get(winners::read), name = "drop_winners",
    }
}
