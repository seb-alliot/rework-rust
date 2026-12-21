//! `/api/dashboard/*` outside a server: the user's notifications, Kotbo's
//! updates and what the dashboard reports of its own use.
use crate::{
    guild::preferences::layout_presets,
    notifications::{self, preferences as notification_preferences},
    telemetry, updates,
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/notifications" => get(notifications::list), name = "notifications",
        "/api/dashboard/notifications/read-all" => post(notifications::read_all), name = "read_notifications",
        "/api/dashboard/notifications/preferences" => get(notification_preferences::read).put(notification_preferences::write), name = "notification_preferences",
        "/api/dashboard/notifications/{id}" => patch(notifications::update).delete(notifications::remove), name = "notification",
        "/api/dashboard/updates" => get(updates::read), name = "updates",
        "/api/dashboard/updates/{update_id}/vote" => post(updates::vote), name = "update_vote",
        "/api/dashboard/updates/{update_id}/feedback" => post(updates::leave_feedback), name = "update_feedback",
        "/api/dashboard/telemetry" => post(telemetry::record), name = "telemetry",
        "/api/dashboard/presets/shared/{share_token}" => get(layout_presets::read_shared), name = "shared_layout_preset",
    }
}
