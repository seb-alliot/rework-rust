//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/reputation`.
use runique::prelude::*;

use super::{overview, settings, votes};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/reputation" => get(overview::read), name = "reputation",
        "/api/dashboard/guilds/{guild_id}/reputation/config" => patch(settings::change), name = "reputation_settings",
        "/api/dashboard/guilds/{guild_id}/reputation/votes" => get(votes::read), name = "reputation_votes",
    }
}
