//! The addresses this crate answers.
use runique::prelude::*;

use super::save_settings;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/settings" => patch(save_settings).put(save_settings), name = "settings",
    }
}
