//! The addresses this crate answers, under `/dashboard/{guild_id}/suggestions`.
use runique::prelude::*;

use super::{change_suggestion, refresh_messages, save_settings, suggestions, voters};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/suggestions" => page(suggestions), name = "server_suggestions",
        "/dashboard/{guild_id}/suggestions/{tab}" => page(suggestions).post(save_settings), name = "server_suggestions_tab",
        "/dashboard/{guild_id}/suggestions/items/{suggestion_id}/voters" => page(voters), name = "server_suggestions_voters",
        "/dashboard/{guild_id}/suggestions/items/{suggestion_id}/{deed}" => post(change_suggestion), name = "server_suggestion_action",
        "/dashboard/{guild_id}/suggestions/messages/refresh" => post(refresh_messages), name = "server_suggestions_refresh",
    }
}
