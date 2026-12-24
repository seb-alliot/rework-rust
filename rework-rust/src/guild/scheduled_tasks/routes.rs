//! The addresses this crate answers.
use runique::prelude::*;

use super::read;
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        // The bot holds the timers: it keeps the writes.
        "/api/dashboard/guilds/{guild_id}/schedules" => get(read).post(forward_to_bot), name = "scheduled_tasks",
    }
}
