//! The addresses this crate answers.
use runique::prelude::*;

use super::{kotbo_name, module_presets, own_settings, save_settings, sections};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/settings" => patch(save_settings).put(save_settings), name = "settings",
        "/api/dashboard/guilds/{guild_id}/template" => put(own_settings::save_template), name = "message_template",
        "/api/dashboard/guilds/{guild_id}/custom-bot/branding" => post(kotbo_name::change), name = "kotbo_name",
        "/api/dashboard/guilds/{guild_id}/presets" => post(module_presets::apply_sent), name = "module_presets",
        "/api/dashboard/guilds/{guild_id}/import" => post(own_settings::import), name = "settings_import",
        "/api/dashboard/guilds/{guild_id}/notifications" => put(own_settings::save_alerts), name = "alert_settings",
        "/api/dashboard/guilds/{guild_id}/command-access" => put(own_settings::save_command_access), name = "command_access",
        "/api/dashboard/guilds/{guild_id}/notifications/features/{key}" => patch(sections::configure), name = "section_settings",
        "/api/dashboard/guilds/{guild_id}/management/features/{key}/role-access" => put(sections::replace_role_rules), name = "section_role_rules",
        "/api/dashboard/guilds/{guild_id}/management/features/{key}/key-access" => put(sections::replace_key_rules), name = "section_key_rules",
    }
}
