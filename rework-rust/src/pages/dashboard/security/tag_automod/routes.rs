//! The addresses this crate answers, under `/dashboard/{guild_id}/security/filters/tags`.
use runique::prelude::*;

use super::{
    add_rule, apply_template, apply_to_server, change_rule, pick_wave_preset, preview_rule,
    save_settings, scan_server, search_servers, tag_automod,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/security/filters/tags" => page(tag_automod), name = "server_tag_automod",
        "/dashboard/{guild_id}/security/filters/tags/settings/{part}" => post(save_settings), name = "server_tag_automod_settings",
        "/dashboard/{guild_id}/security/filters/tags/templates/{template}" => post(apply_template), name = "server_tag_automod_template",
        "/dashboard/{guild_id}/security/filters/tags/wave-presets/{preset}" => post(pick_wave_preset), name = "server_tag_automod_wave_preset",
        "/dashboard/{guild_id}/security/filters/tags/scan" => post(scan_server), name = "server_tag_automod_scan",
        "/dashboard/{guild_id}/security/filters/tags/rescan" => post(apply_to_server), name = "server_tag_automod_rescan",
        "/dashboard/{guild_id}/security/filters/tags/preview" => post(preview_rule), name = "server_tag_automod_preview",
        "/dashboard/{guild_id}/security/filters/tags/servers" => get(search_servers), name = "server_tag_automod_servers",
        "/dashboard/{guild_id}/security/filters/tags/rules" => post(add_rule), name = "server_tag_automod_rules",
        "/dashboard/{guild_id}/security/filters/tags/rules/{rule_id}/{change}" => post(change_rule), name = "server_tag_automod_rule",
    }
}
