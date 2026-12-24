//! The addresses this crate answers.
use runique::prelude::*;

use super::setup_journey;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/setup" => get(setup_journey), name = "setup",
    }
}
