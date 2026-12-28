//! The addresses this crate answers.
use runique::prelude::*;

use crate::{achievements, broadcast, feature_pages, feedback};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/admin/feedback" => page(feedback::feedback), name = "administration_feedback_page",
        "/admin/feedback/statuses" => post(feedback::set_statuses), name = "administration_feedback_set_statuses",
        "/admin/feedback/{feedback_id}/status" => post(feedback::set_status), name = "administration_feedback_set_status",
        "/admin/feedback/{feedback_id}/reply" => post(feedback::reply), name = "administration_feedback_reply",
        "/admin/achievements" => page(achievements::achievements), name = "administration_achievements_page",
        "/admin/achievements/grants" => post(achievements::give), name = "administration_achievements_give",
        "/admin/achievements/grants/{achievement_id}/{user_id}/remove" => post(achievements::take_back), name = "administration_achievements_take_back",
        "/admin/broadcast" => page(broadcast::broadcast), name = "administration_broadcast_page",
        "/admin/broadcast/simulate" => post(broadcast::simulate), name = "administration_broadcast_simulate",
        "/admin/broadcast/send" => post(broadcast::send), name = "administration_broadcast_send",
        "/admin/broadcast/templates/save" => post(broadcast::save_template), name = "administration_broadcast_save_template",
        "/admin/broadcast/templates/{template_id}/remove" => post(broadcast::remove_template), name = "administration_broadcast_remove_template",
        "/admin/broadcast/pictures/{media_id}/remove" => post(broadcast::remove_picture), name = "administration_broadcast_remove_picture",
        "/admin/broadcast/announcements/{announcement_id}/cancel" => post(broadcast::cancel), name = "administration_broadcast_cancel",
        "/admin/broadcast/announcements/{announcement_id}/remove" => post(broadcast::remove), name = "administration_broadcast_remove",
        "/admin/broadcast/sources/follow" => post(broadcast::follow_all), name = "administration_broadcast_follow_all",
        "/admin/broadcast/sources/{lang}/save" => post(broadcast::save_source), name = "administration_broadcast_save_source",
        "/admin/broadcast/sources/{lang}/clear" => post(broadcast::clear_source), name = "administration_broadcast_clear_source",
        "/admin/broadcast/servers/{guild_id}/follow" => post(broadcast::follow), name = "administration_broadcast_follow",
        "/admin/broadcast/servers/{guild_id}/channel" => post(broadcast::choose_channel), name = "administration_broadcast_choose_channel",
        "/admin/feature-pages" => page(feature_pages::feature_pages), name = "administration_feature_pages_page",
        "/admin/feature-pages/import" => post(feature_pages::import), name = "administration_feature_pages_import",
        "/admin/feature-pages/save" => post(feature_pages::add), name = "administration_feature_pages_add",
        "/admin/feature-pages/{page_id}/save" => post(feature_pages::edit), name = "administration_feature_pages_edit",
        "/admin/feature-pages/{page_id}/remove" => post(feature_pages::remove), name = "administration_feature_pages_remove",
    }
}
