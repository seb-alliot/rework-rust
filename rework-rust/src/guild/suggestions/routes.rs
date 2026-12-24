//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/suggestions`.
use runique::prelude::*;

use super::{history, overview, voters};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/suggestions" => get(overview::read), name = "suggestions",
        "/api/dashboard/guilds/{guild_id}/suggestions/list" => get(history::read), name = "suggestion_list",
        "/api/dashboard/guilds/{guild_id}/suggestions/{suggestion_id}/voters" => get(voters::read), name = "suggestion_voters",
    }
}
