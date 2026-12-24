//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}`.
use runique::prelude::*;

use super::state;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}" => get(state), name = "guild",
        "/api/dashboard/guilds/{guild_id}/state" => get(state), name = "guild_state",
    }
}
