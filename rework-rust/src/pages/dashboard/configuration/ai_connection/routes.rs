//! The addresses this crate answers, under `/dashboard/{guild_id}/mcp-settings`.
use runique::prelude::*;

use super::{delete_key, make_key, mcp_settings, server_tone::save_tone};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/mcp-settings" => page(mcp_settings).post(make_key), name = "server_mcp_settings",
        "/dashboard/{guild_id}/mcp-settings/keys/{key_id}/delete" => post(delete_key), name = "server_mcp_key_delete",
        "/dashboard/{guild_id}/mcp-settings/tone" => post(save_tone), name = "server_mcp_tone",
    }
}
