//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/message-logs`.
use runique::prelude::*;

use super::{configure, read_channels, read_found, read_state, remove, remove_many};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/message-logs" => delete(remove_many), name = "message_logs",
        "/api/dashboard/guilds/{guild_id}/message-logs/search" => get(read_found), name = "message_logs_search",
        "/api/dashboard/guilds/{guild_id}/message-logs/channels" => get(read_channels), name = "message_logs_channels",
        "/api/dashboard/guilds/{guild_id}/message-logs/stats" => get(read_state), name = "message_logs_stats",
        "/api/dashboard/guilds/{guild_id}/message-logs/config" => patch(configure), name = "message_logs_config",
        "/api/dashboard/guilds/{guild_id}/message-logs/{message_log_id}" => delete(remove), name = "message_log",
    }
}
