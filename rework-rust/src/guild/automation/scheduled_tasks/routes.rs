//! The addresses this crate answers.
use runique::prelude::*;

use super::{read, writes};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/schedules" => get(read).post(writes::add), name = "scheduled_tasks",
        "/api/dashboard/guilds/{guild_id}/schedules/{schedule_id}" => patch(writes::change_sent).delete(writes::remove_sent), name = "scheduled_task",
        "/api/dashboard/guilds/{guild_id}/schedules/{schedule_id}/run" => post(writes::run_sent), name = "scheduled_task_run",
    }
}
