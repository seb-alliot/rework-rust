//! The addresses this crate answers, under `/api/dashboard/notifications`.
use runique::prelude::*;

use super::{list, preferences, read_all, remove, update};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/notifications" => get(list), name = "notifications",
        "/api/dashboard/notifications/read-all" => post(read_all), name = "read_notifications",
        "/api/dashboard/notifications/preferences" => get(preferences::read).put(preferences::save_preferences), name = "notification_preferences",
        "/api/dashboard/notifications/{id}" => patch(update).delete(remove), name = "notification",
    }
}
