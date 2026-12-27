//! The addresses this crate answers, under `/dashboard/{guild_id}/message-search`.
use runique::prelude::*;

use super::{delete_message, message_search, save_settings, switch_cache, switch_recording};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/message-search" => page(message_search), name = "server_message_search",
        "/dashboard/{guild_id}/message-search/{tab}" => page(message_search).post(save_settings), name = "server_message_search_tab",
        "/dashboard/{guild_id}/message-search/recording/{state}" => post(switch_recording), name = "server_message_recording",
        "/dashboard/{guild_id}/message-search/cache/{state}" => post(switch_cache), name = "server_message_cache",
        "/dashboard/{guild_id}/message-search/messages/{message_log_id}/delete" => post(delete_message), name = "server_message_removal",
    }
}
