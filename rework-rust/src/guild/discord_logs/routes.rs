//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}`.
use runique::prelude::*;

use super::{
    journal::{read_activity, read_entries, saved_views},
    publication_settings, read, structural_changes,
};
use base_bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/audit-events" => get(structural_changes::read), name = "structural_changes",
        // The bot holds these settings in its memory: it saves them itself.
        "/api/dashboard/guilds/{guild_id}/audit-events/config" => get(structural_changes::read_settings).patch(forward_to_bot), name = "structural_changes_settings",
        "/api/dashboard/guilds/{guild_id}/audit-events/executors" => get(structural_changes::read_authors), name = "structural_changes_authors",
        "/api/dashboard/guilds/{guild_id}/logs/event-configs" => get(read).put(forward_to_bot), name = "log_event_settings",
        "/api/dashboard/guilds/{guild_id}/logs/activity" => get(read_activity), name = "journal_activity",
        "/api/dashboard/guilds/{guild_id}/logs/entries" => get(read_entries), name = "journal_entries",
        "/api/dashboard/guilds/{guild_id}/logs/settings" => get(publication_settings::read).put(forward_to_bot), name = "log_publication_settings",
        "/api/dashboard/guilds/{guild_id}/logs/views" => get(saved_views::read).post(saved_views::add), name = "journal_views",
        "/api/dashboard/guilds/{guild_id}/logs/views/shared/{token}" => get(saved_views::read_shared), name = "journal_shared_view",
        "/api/dashboard/guilds/{guild_id}/logs/views/{view_id}" => patch(saved_views::change).delete(saved_views::remove), name = "journal_view",
    }
}
