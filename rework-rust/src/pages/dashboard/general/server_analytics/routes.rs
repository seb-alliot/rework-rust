//! The addresses this crate answers, under `/dashboard/{guild_id}/analytics`.
use runique::prelude::*;

use super::{analytics, category_sheet, channel_sheet, server_sheet, writes};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/analytics" => page(analytics), name = "server_analytics",
        "/dashboard/{guild_id}/analytics/{tab}" => page(analytics), name = "server_analytics_tab",
        "/dashboard/{guild_id}/analytics/channels/{channel_id}" => page(channel_sheet::channel_sheet), name = "server_channel_sheet",
        "/dashboard/{guild_id}/analytics/channels/{channel_id}/{tab}" => page(channel_sheet::channel_sheet), name = "server_channel_sheet_tab",
        "/dashboard/{guild_id}/analytics/categories/{category_id}" => page(category_sheet::category_sheet), name = "server_category_sheet",
        "/dashboard/{guild_id}/analytics/categories/{category_id}/{tab}" => page(category_sheet::category_sheet), name = "server_category_sheet_tab",
        "/dashboard/{guild_id}/analytics/servers/{server_id}" => page(server_sheet::server_sheet), name = "server_other_server_sheet",
        "/dashboard/{guild_id}/analytics/servers/{server_id}/{tab}" => page(server_sheet::server_sheet), name = "server_other_server_sheet_tab",
        "/dashboard/{guild_id}/analytics/views/save" => post(writes::save_view), name = "server_analytics_save_view",
        "/dashboard/{guild_id}/analytics/views/{id}/delete" => post(writes::delete_view), name = "server_analytics_delete_view",
        "/dashboard/{guild_id}/analytics/notes/add" => post(writes::add_note), name = "server_analytics_add_note",
        "/dashboard/{guild_id}/analytics/notes/{id}/delete" => post(writes::delete_note), name = "server_analytics_delete_note",
        "/dashboard/{guild_id}/analytics/alerts/save/{id}" => post(writes::save_alert), name = "server_analytics_save_alert",
        "/dashboard/{guild_id}/analytics/alerts/{id}/{deed}" => post(writes::act_on_alert), name = "server_analytics_act_on_alert",
        "/dashboard/{guild_id}/analytics/reports/save/{id}" => post(writes::save_report), name = "server_analytics_save_report",
        "/dashboard/{guild_id}/analytics/reports/{id}/{deed}" => post(writes::act_on_report), name = "server_analytics_act_on_report",
        "/dashboard/{guild_id}/analytics/words/enable" => post(writes::enable_words), name = "server_analytics_enable_words",
        "/dashboard/{guild_id}/analytics/members/rescan" => post(writes::count_members_again), name = "server_analytics_count_members",
        "/dashboard/{guild_id}/analytics/emoji-bans/add" => post(writes::ban_emoji), name = "server_analytics_ban_emoji",
        "/dashboard/{guild_id}/analytics/emoji-bans/{id}/delete" => post(writes::allow_emoji), name = "server_analytics_allow_emoji",
        "/dashboard/{guild_id}/analytics/ghosts/save" => post(writes::save_silent_members), name = "server_analytics_save_silent_members",
        "/dashboard/{guild_id}/analytics/ghosts/recompute" => post(writes::recompute_silent_members), name = "server_analytics_recompute_silent_members",
        "/dashboard/{guild_id}/analytics/ghosts/prune" => post(writes::remove_silent_members), name = "server_analytics_remove_silent_members",
    }
}
