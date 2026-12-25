//! The addresses this crate answers, under `/dashboard/{guild_id}/channels-management`.
use runique::prelude::*;

use super::{
    change_button, change_channel, change_counter, change_generator, change_naming_rule,
    change_open_channel, change_panel, change_pinned, change_question, change_rules,
    channels_management, new_counter, new_generator, new_question, save_button, save_counter,
    save_generator, save_naming_rule, save_panel, save_question, save_rules, save_settings,
    scan_history,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/channels-management" => page(channels_management), name = "server_channels",
        "/dashboard/{guild_id}/channels-management/{tab}" => page(channels_management).post(save_settings), name = "server_channels_tab",
        "/dashboard/{guild_id}/channels-management/by-channel/{channel_id}/{change}" => post(change_channel), name = "server_channel_feature_switch",
        "/dashboard/{guild_id}/channels-management/sticky/{channel_id}/{change}" => post(change_pinned), name = "server_channels_pinned",
        "/dashboard/{guild_id}/channels-management/stats/scan" => post(scan_history), name = "server_channels_scan",
        "/dashboard/{guild_id}/channels-management/stats/own/{row}" => page(new_counter).post(save_counter), name = "server_channels_counter",
        "/dashboard/{guild_id}/channels-management/stats/own/{row}/{change}" => post(change_counter), name = "server_channels_counter_change",
        "/dashboard/{guild_id}/channels-management/temp-voice/generators/{row}" => page(new_generator).post(save_generator), name = "server_channels_generator",
        "/dashboard/{guild_id}/channels-management/temp-voice/generators/{row}/{change}" => post(change_generator), name = "server_channels_generator_change",
        "/dashboard/{guild_id}/channels-management/temp-voice/{channel_id}/{change}" => post(change_open_channel), name = "server_channels_open",
        "/dashboard/{guild_id}/channels-management/auto-thread/rules" => post(save_rules), name = "server_channels_rules",
        "/dashboard/{guild_id}/channels-management/auto-thread/rules/{config_id}/{change}" => post(change_rules), name = "server_channels_rules_change",
        "/dashboard/{guild_id}/channels-management/auto-thread/rules/{config_id}/naming/{row}" => post(save_naming_rule), name = "server_channels_naming_rule",
        "/dashboard/{guild_id}/channels-management/auto-thread/rules/{config_id}/naming/{row}/{change}" => post(change_naming_rule), name = "server_channels_naming_rule_change",
        "/dashboard/{guild_id}/channels-management/auto-thread/panels" => post(save_panel), name = "server_channels_panels",
        "/dashboard/{guild_id}/channels-management/auto-thread/panels/{panel_id}/{change}" => post(change_panel), name = "server_channels_panel_change",
        "/dashboard/{guild_id}/channels-management/auto-thread/panels/{panel_id}/buttons/{row}" => post(save_button), name = "server_channels_button",
        "/dashboard/{guild_id}/channels-management/auto-thread/panels/{panel_id}/buttons/{row}/{change}" => post(change_button), name = "server_channels_button_change",
        "/dashboard/{guild_id}/channels-management/auto-thread/panels/{panel_id}/buttons/{button_id}/questions/{row}" => page(new_question).post(save_question), name = "server_channels_question",
        "/dashboard/{guild_id}/channels-management/auto-thread/panels/{panel_id}/buttons/{button_id}/questions/{row}/{change}" => post(change_question), name = "server_channels_question_change",
    }
}
