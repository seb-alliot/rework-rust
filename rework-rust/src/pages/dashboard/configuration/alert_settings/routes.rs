//! The addresses this crate answers, under `/dashboard/{guild_id}/alerts`.
use runique::prelude::*;

use super::{alert_settings, reset_settings, save_settings};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/alerts" => page(alert_settings).post(save_settings), name = "server_alerts",
        "/dashboard/{guild_id}/alerts/reset" => post(reset_settings), name = "server_alerts_reset",
    }
}
