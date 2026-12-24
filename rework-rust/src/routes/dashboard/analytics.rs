//! The figures of the server, the sheets they lead to and its pulse:
//! `pages/dashboard/general/{server_analytics,server_pulse}/`.
use super::page;
use crate::pages::dashboard;
use crate::pages::dashboard::general;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/analytics" => page(dashboard::general::server_analytics::analytics), name = "server_analytics",
        "/dashboard/{guild_id}/analytics/{tab}" => page(dashboard::general::server_analytics::analytics), name = "server_analytics_tab",
        "/dashboard/{guild_id}/analytics/channels/{channel_id}" => page(dashboard::general::server_analytics::channel_sheet::channel_sheet), name = "server_channel_sheet",
        "/dashboard/{guild_id}/analytics/channels/{channel_id}/{tab}" => page(dashboard::general::server_analytics::channel_sheet::channel_sheet), name = "server_channel_sheet_tab",
        "/dashboard/{guild_id}/analytics/categories/{category_id}" => page(dashboard::general::server_analytics::category_sheet::category_sheet), name = "server_category_sheet",
        "/dashboard/{guild_id}/analytics/categories/{category_id}/{tab}" => page(dashboard::general::server_analytics::category_sheet::category_sheet), name = "server_category_sheet_tab",
        "/dashboard/{guild_id}/analytics/servers/{server_id}" => page(dashboard::general::server_analytics::server_sheet::server_sheet), name = "server_other_server_sheet",
        "/dashboard/{guild_id}/analytics/servers/{server_id}/{tab}" => page(dashboard::general::server_analytics::server_sheet::server_sheet), name = "server_other_server_sheet_tab",
        "/dashboard/{guild_id}/pulse" => page(dashboard::general::server_pulse::pulse), name = "server_pulse",
        "/dashboard/{guild_id}/pulse/{tab}" => page(dashboard::general::server_pulse::pulse), name = "server_pulse_tab",
        "/dashboard/{guild_id}/pulse/recompute" => post(general::server_pulse::writes::recompute), name = "server_pulse_recompute",
        "/dashboard/{guild_id}/pulse/watch" => post(general::server_pulse::writes::watch), name = "server_pulse_watch",
        "/dashboard/{guild_id}/analytics/views/save" => post(general::server_analytics::writes::save_view), name = "server_analytics_save_view",
        "/dashboard/{guild_id}/analytics/views/{id}/delete" => post(general::server_analytics::writes::delete_view), name = "server_analytics_delete_view",
        "/dashboard/{guild_id}/analytics/notes/add" => post(general::server_analytics::writes::add_note), name = "server_analytics_add_note",
        "/dashboard/{guild_id}/analytics/notes/{id}/delete" => post(general::server_analytics::writes::delete_note), name = "server_analytics_delete_note",
        "/dashboard/{guild_id}/analytics/alerts/save/{id}" => post(general::server_analytics::writes::save_alert), name = "server_analytics_save_alert",
        "/dashboard/{guild_id}/analytics/alerts/{id}/{deed}" => post(general::server_analytics::writes::act_on_alert), name = "server_analytics_act_on_alert",
        "/dashboard/{guild_id}/analytics/reports/save/{id}" => post(general::server_analytics::writes::save_report), name = "server_analytics_save_report",
        "/dashboard/{guild_id}/analytics/reports/{id}/{deed}" => post(general::server_analytics::writes::act_on_report), name = "server_analytics_act_on_report",
        "/dashboard/{guild_id}/analytics/words/enable" => post(general::server_analytics::writes::enable_words), name = "server_analytics_enable_words",
        "/dashboard/{guild_id}/analytics/members/rescan" => post(general::server_analytics::writes::count_members_again), name = "server_analytics_count_members",
        "/dashboard/{guild_id}/analytics/emoji-bans/add" => post(general::server_analytics::writes::ban_emoji), name = "server_analytics_ban_emoji",
        "/dashboard/{guild_id}/analytics/emoji-bans/{id}/delete" => post(general::server_analytics::writes::allow_emoji), name = "server_analytics_allow_emoji",
        "/dashboard/{guild_id}/analytics/ghosts/save" => post(general::server_analytics::writes::save_silent_members), name = "server_analytics_save_silent_members",
        "/dashboard/{guild_id}/analytics/ghosts/recompute" => post(general::server_analytics::writes::recompute_silent_members), name = "server_analytics_recompute_silent_members",
        "/dashboard/{guild_id}/analytics/ghosts/prune" => post(general::server_analytics::writes::remove_silent_members), name = "server_analytics_remove_silent_members",
    }
}
