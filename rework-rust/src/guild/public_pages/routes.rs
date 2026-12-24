//! The addresses this crate answers.
use runique::prelude::*;

use super::theme;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/public-theme" => get(theme::read).put(theme::save_theme), name = "public_theme",
    }
}
