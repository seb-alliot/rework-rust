//! The addresses this crate answers, under `/dashboard/{guild_id}/logs`.
use runique::prelude::*;

use super::{
    discord_logs,
    parts::{
        earlier_days, entry_detail, export_file, export_summary, export_window, news, view_creation,
    },
    view_writes::{keep_view, pick_expansion, update_view},
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/logs" => page(discord_logs), name = "server_logs",
        "/dashboard/{guild_id}/logs/{tab}" => page(discord_logs), name = "server_logs_tab",
        "/dashboard/{guild_id}/logs/days" => get(earlier_days), name = "server_logs_days",
        "/dashboard/{guild_id}/logs/news" => get(news), name = "server_logs_news",
        "/dashboard/{guild_id}/logs/entries/{entry_id}" => get(entry_detail), name = "server_logs_entry",
        "/dashboard/{guild_id}/logs/export" => get(export_window), name = "server_logs_export",
        "/dashboard/{guild_id}/logs/export/summary" => get(export_summary), name = "server_logs_export_summary",
        "/dashboard/{guild_id}/logs/export/file" => get(export_file), name = "server_logs_export_file",
        "/dashboard/{guild_id}/logs/views/new" => get(view_creation), name = "server_logs_view_creation",
        "/dashboard/{guild_id}/logs/views" => post(keep_view), name = "server_logs_views",
        "/dashboard/{guild_id}/logs/views/{view_id}" => post(update_view), name = "server_logs_view",
        "/dashboard/{guild_id}/logs/expand" => post(pick_expansion), name = "server_logs_expansion",
    }
}
