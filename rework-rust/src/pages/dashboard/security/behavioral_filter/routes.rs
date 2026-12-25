//! The addresses this crate answers, under `/dashboard/{guild_id}/security/filters/behavioral`.
use runique::prelude::*;

use super::{behavioral_filter, judge_detection, save_settings};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/security/filters/behavioral" => page(behavioral_filter).post(save_settings), name = "server_behavioral_filter",
        "/dashboard/{guild_id}/security/filters/behavioral/detections/{sample_id}" => post(judge_detection), name = "server_behavioral_filter_detection",
    }
}
