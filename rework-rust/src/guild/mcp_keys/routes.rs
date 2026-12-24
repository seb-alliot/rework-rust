//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/mcp-keys`.
use runique::prelude::*;

use super::{create, read, read_direct_link, turn_off};

pub fn routes() -> Routes {
    urlpatterns! {
        // The bot runs the MCP server: `/mcp-logs` stays its own.
        "/api/dashboard/guilds/{guild_id}/mcp-keys" => get(read).post(create), name = "mcp_keys",
        "/api/dashboard/guilds/{guild_id}/mcp-keys/{key_id}" => delete(turn_off), name = "mcp_key",
        "/api/dashboard/guilds/{guild_id}/mcp-keys/{key_id}/direct-url" => get(read_direct_link), name = "mcp_key_direct_link",
    }
}
