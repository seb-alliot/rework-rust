//! The addresses this crate answers, under `/dashboard/{guild_id}/management`.
use runique::prelude::*;

use super::{
    apply_preset, change_member_file, management_center, save_language, save_rights, save_section,
    save_settings, save_timezone,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/management" => page(management_center), name = "server_management",
        "/dashboard/{guild_id}/management/language" => post(save_language), name = "server_management_language",
        "/dashboard/{guild_id}/management/timezone" => post(save_timezone), name = "server_management_timezone",
        "/dashboard/{guild_id}/management/settings" => post(save_settings), name = "server_management_settings",
        "/dashboard/{guild_id}/management/section" => post(save_section), name = "server_management_of_section",
        "/dashboard/{guild_id}/management/rights" => post(save_rights), name = "server_management_rights",
        "/dashboard/{guild_id}/management/preset" => post(apply_preset), name = "server_management_preset",
        "/dashboard/{guild_id}/management/member-file/{change}" => post(change_member_file), name = "server_management_member_file",
        "/dashboard/{guild_id}/management/{section}" => page(management_center), name = "server_management_section",
    }
}
