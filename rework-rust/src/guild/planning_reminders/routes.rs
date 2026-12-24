//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/reminders`.
use runique::prelude::*;

use super::{create, read, remove};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/reminders" => get(read).post(create), name = "planning_reminders",
        "/api/dashboard/guilds/{guild_id}/reminders/{reminder_id}" => delete(remove), name = "planning_reminder",
    }
}
