//! `/api/dashboard/guilds/{guild_id}`: the server's state, its first setup and its settings.
use crate::{
    bot::relay::forward_to_bot,
    guild::{
        backups, channels, language, modules, onboarding, preferences, preferences::layout_presets,
        settings, setup, state::state, timezone, update_channel,
    },
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}" => get(state), name = "guild",
        "/api/dashboard/guilds/{guild_id}/state" => get(state), name = "guild_state",
        "/api/dashboard/guilds/{guild_id}/onboarding/state" => get(onboarding::read).put(onboarding::write), name = "onboarding_state",
        "/api/dashboard/guilds/{guild_id}/onboarding/complete" => post(onboarding::complete), name = "onboarding_complete",

        "/api/dashboard/guilds/{guild_id}/language" => get(language::read).patch(language::write), name = "language",
        "/api/dashboard/guilds/{guild_id}/timezone" => get(timezone::read).patch(timezone::write), name = "timezone",
        "/api/dashboard/guilds/{guild_id}/channels" => get(channels::list), name = "channels",
        "/api/dashboard/guilds/{guild_id}/settings" => patch(settings::write).put(settings::write), name = "settings",
        "/api/dashboard/guilds/{guild_id}/backups" => get(backups::read).post(forward_to_bot), name = "backups",
        // `backups/import`, which the bot answers, has the shape of a backup's address.
        "/api/dashboard/guilds/{guild_id}/backups/{backup_id}" => delete(backups::remove).post(forward_to_bot), name = "backup",
        "/api/dashboard/guilds/{guild_id}/backups/{backup_id}/export" => get(backups::export::read), name = "backup_export",

        // `modules/stats`, only read, has the shape of a module's address.
        "/api/dashboard/guilds/{guild_id}/modules/{module_id}" => put(modules::switch::write).get(forward_to_bot), name = "module",
        "/api/dashboard/guilds/{guild_id}/presets" => post(modules::presets::apply), name = "module_presets",

        "/api/dashboard/guilds/{guild_id}/patch-notes" => get(update_channel::read).put(update_channel::write), name = "update_channel",

        "/api/dashboard/guilds/{guild_id}/setup" => get(setup::setup_journey), name = "setup",
        "/api/dashboard/guilds/{guild_id}/user-settings" => get(preferences::read).put(preferences::write), name = "user_settings",
        "/api/dashboard/guilds/{guild_id}/layout-presets" => get(layout_presets::read).post(layout_presets::create), name = "layout_presets",
        "/api/dashboard/guilds/{guild_id}/layout-presets/import" => post(layout_presets::import), name = "layout_preset_import",
        "/api/dashboard/guilds/{guild_id}/layout-presets/{preset_id}" => delete(layout_presets::remove), name = "layout_preset",
        "/api/dashboard/guilds/{guild_id}/layout-presets/{preset_id}/share" => post(layout_presets::share), name = "layout_preset_share",
        "/api/dashboard/guilds/{guild_id}/layout-presets/{preset_id}/apply" => post(layout_presets::apply), name = "layout_preset_apply",
    }
}
