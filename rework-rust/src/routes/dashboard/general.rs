//! The home, the notifications, the profile and the other pages of
//! `pages/dashboard/general/`, with what they write.
use super::page;
use crate::pages::dashboard;
use crate::pages::dashboard::general;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}" => page(dashboard::general::home::home), name = "server_home",
        "/dashboard/{guild_id}/notifications" => page(dashboard::general::notifications::notifications), name = "server_notifications",
        "/dashboard/{guild_id}/userSettings" => page(dashboard::general::user_settings::user_settings), name = "server_user_settings",
        "/dashboard/{guild_id}/userSettings/{tab}" => page(dashboard::general::user_settings::user_settings), name = "server_user_settings_tab",
        "/dashboard/{guild_id}/profile" => page(dashboard::general::profile::profile), name = "server_profile",
        "/dashboard/{guild_id}/profile/{first}" => page(dashboard::general::profile::profile), name = "server_profile_first",
        "/dashboard/{guild_id}/profile/{first}/{second}" => page(dashboard::general::profile::profile), name = "server_profile_second",
        "/dashboard/{guild_id}/partnerships" => page(dashboard::general::retired_feature::partnerships), name = "server_partnerships",
        "/dashboard/{guild_id}/partnerships/{*rest}" => page(dashboard::general::retired_feature::partnerships), name = "server_partnerships_rest",
        "/dashboard/{guild_id}/daily-algo" => page(dashboard::general::retired_feature::daily_algo), name = "server_daily_algo",
        "/dashboard/{guild_id}/daily-algo/{*rest}" => page(dashboard::general::retired_feature::daily_algo), name = "server_daily_algo_rest",
        "/dashboard/{guild_id}/setup" => page(dashboard::general::server_setup::setup), name = "server_setup",
        "/dashboard/{guild_id}/ticket-reviews" => page(dashboard::general::ticket_reviews::ticket_reviews), name = "server_ticket_reviews",
        "/dashboard/{guild_id}/updates" => page(dashboard::general::kotbo_updates::updates), name = "server_updates",
        "/dashboard/{guild_id}/home/presets" => get(general::home::kept_layouts::read), name = "server_home_presets",
        "/dashboard/{guild_id}/home/presets/save" => post(general::home::writes::keep_layout), name = "server_home_keep_layout",
        "/dashboard/{guild_id}/home/presets/import" => post(general::home::writes::import_layout), name = "server_home_import_layout",
        "/dashboard/{guild_id}/home/presets/shared/{token}" => post(general::home::writes::import_shared), name = "server_home_import_shared",
        "/dashboard/{guild_id}/home/presets/{preset_id}/{deed}" => post(general::home::writes::act_on_layout), name = "server_home_act_on_layout",
        "/dashboard/{guild_id}/home/layout/save" => post(general::home::writes::save_layout), name = "server_home_save_layout",
        "/dashboard/{guild_id}/home/todo/{deed}" => post(general::home::writes::put_aside), name = "server_home_put_aside",
        "/dashboard/{guild_id}/home/notifications/{notification_id}/read" => post(general::home::writes::read_notification), name = "server_home_read_notification",
        "/dashboard/{guild_id}/home/language" => post(general::home::writes::save_language), name = "server_home_language",
        "/dashboard/{guild_id}/home/timezone" => post(general::home::writes::save_timezone), name = "server_home_timezone",
        "/dashboard/{guild_id}/setup/language" => post(general::server_setup::writes::save_language), name = "server_setup_language",
        "/dashboard/{guild_id}/setup/apply" => post(general::server_setup::writes::lay_out), name = "server_setup_apply",
        "/dashboard/{guild_id}/updates/channel" => post(general::kotbo_updates::writes::choose_channel), name = "server_updates_channel",
        "/dashboard/{guild_id}/updates/{update_id}/vote" => post(general::kotbo_updates::writes::vote), name = "server_updates_vote",
        "/dashboard/{guild_id}/updates/{update_id}/feedback" => post(general::kotbo_updates::writes::leave_feedback), name = "server_updates_feedback",
        "/dashboard/{guild_id}/notifications/read-all" => post(general::notifications::writes::read_all), name = "server_notifications_read_all",
        "/dashboard/{guild_id}/notifications/{notification_id}/{deed}" => post(general::notifications::writes::act), name = "server_notifications_act",
        "/dashboard/{guild_id}/profile/rank_card/save" => post(general::profile::writes::save_rank_card), name = "server_profile_save_rank_card",
        "/dashboard/{guild_id}/profile/notes/{member_id}/add" => post(general::profile::writes::add_note), name = "server_profile_add_note",
        "/dashboard/{guild_id}/profile/notes/{member_id}/{note_id}/delete" => post(general::profile::writes::delete_note), name = "server_profile_delete_note",
        "/dashboard/{guild_id}/profile/resignation/send" => post(general::profile::writes::resign), name = "server_profile_resign",
        "/dashboard/{guild_id}/profile/api_keys/create" => post(general::profile::writes::create_key), name = "server_profile_create_key",
        "/dashboard/{guild_id}/profile/api_keys/{key_id}/revoke" => post(general::profile::writes::revoke_key), name = "server_profile_revoke_key",
        "/dashboard/{guild_id}/userSettings/notifications/save" => post(general::user_settings::writes::save_family), name = "server_user_settings_save_family",
        "/dashboard/{guild_id}/userSettings/widget/{deed}" => post(general::user_settings::writes::act_on_widget), name = "server_user_settings_widget",
    }
}
