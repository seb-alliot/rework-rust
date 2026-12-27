//! The addresses this crate answers, under `/dashboard/{guild_id}/notifications`.
use runique::prelude::*;

use super::{bell, notifications, writes};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/notifications" => page(notifications), name = "server_notifications",
        "/dashboard/{guild_id}/notifications/bell" => get(bell::bell), name = "server_notifications_bell",
        "/dashboard/{guild_id}/notifications/read-all" => post(writes::read_all), name = "server_notifications_read_all",
        "/dashboard/{guild_id}/notifications/{notification_id}/{deed}" => post(writes::act_on_notification), name = "server_notification_action",
    }
}
