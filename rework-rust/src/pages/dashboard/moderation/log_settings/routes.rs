//! The addresses this crate answers, under `/dashboard/{guild_id}/logs/settings`.
use runique::prelude::*;

use super::{log_settings, writes};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/logs/settings" => page(log_settings), name = "log_settings",
        "/dashboard/{guild_id}/logs/settings/display" => post(writes::save_display), name = "log_settings_display",
        "/dashboard/{guild_id}/logs/settings/channel" => post(writes::save_usual_channel), name = "log_settings_channel",
        "/dashboard/{guild_id}/logs/settings/ignored" => post(writes::save_ignored_channels), name = "log_settings_ignored",
        "/dashboard/{guild_id}/logs/settings/families" => post(writes::save_families), name = "log_settings_families",
        "/dashboard/{guild_id}/logs/settings/types" => post(writes::save_types), name = "log_settings_types",
        "/dashboard/{guild_id}/logs/settings/types/test" => post(writes::try_type), name = "log_settings_trial",
        "/dashboard/{guild_id}/logs/settings/capture" => post(writes::save_capture), name = "log_settings_capture",
    }
}
