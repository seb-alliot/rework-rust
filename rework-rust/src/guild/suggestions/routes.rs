//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/suggestions`.
use runique::prelude::*;

use super::{decisions, history, overview, settings_changes, staff_actions, voters};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/suggestions" => get(overview::read), name = "suggestions",
        "/api/dashboard/guilds/{guild_id}/suggestions/list" => get(history::read), name = "suggestion_list",
        "/api/dashboard/guilds/{guild_id}/suggestions/config" => patch(settings_changes::save), name = "suggestion_config",
        "/api/dashboard/guilds/{guild_id}/suggestions/refresh" => post(staff_actions::refresh), name = "suggestion_refresh",
        "/api/dashboard/guilds/{guild_id}/suggestions/{suggestion_id}" => delete(staff_actions::remove), name = "suggestion",
        "/api/dashboard/guilds/{guild_id}/suggestions/{suggestion_id}/resolve" => post(decisions::resolve), name = "suggestion_decision",
        "/api/dashboard/guilds/{guild_id}/suggestions/{suggestion_id}/voters" => get(voters::read), name = "suggestion_voters",
    }
}
