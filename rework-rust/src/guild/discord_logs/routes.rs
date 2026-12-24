//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}`.
use runique::prelude::*;

use super::{read, structural_changes};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/audit-events" => get(structural_changes::read), name = "structural_changes",
        // The bot holds these settings in its memory: it saves them itself.
        "/api/dashboard/guilds/{guild_id}/audit-events/config" => get(structural_changes::read_settings).patch(forward_to_bot), name = "structural_changes_settings",
        "/api/dashboard/guilds/{guild_id}/audit-events/executors" => get(structural_changes::read_authors), name = "structural_changes_authors",
        "/api/dashboard/guilds/{guild_id}/logs/event-configs" => get(read).put(forward_to_bot), name = "log_event_settings",
    }
}
