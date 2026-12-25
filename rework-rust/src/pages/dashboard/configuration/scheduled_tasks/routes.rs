//! The addresses this crate answers, under `/dashboard/{guild_id}/schedules`.
use runique::prelude::*;

use super::{change_task, save_task, schedules};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/schedules" => page(schedules).post(save_task), name = "server_schedules",
        "/dashboard/{guild_id}/schedules/{task_id}/{change}" => post(change_task), name = "server_schedule_change",
    }
}
