//! The addresses this crate answers, under `/dashboard/{guild_id}/security/aegis`.
use runique::prelude::*;

use super::{aegis, change_state, decide_detection, save_settings, test_sentence};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/security/aegis" => page(aegis).post(save_settings), name = "server_aegis",
        "/dashboard/{guild_id}/security/aegis/test" => post(test_sentence), name = "server_aegis_test",
        "/dashboard/{guild_id}/security/aegis/{change}" => post(change_state), name = "server_aegis_change",
        "/dashboard/{guild_id}/security/aegis/detections/{detection_id}/{verdict}" => post(decide_detection), name = "server_aegis_detection",
    }
}
