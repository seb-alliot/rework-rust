//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}`.
use runique::prelude::*;

use super::{tasks, widgets};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/home-tasks" => get(tasks::read), name = "home_tasks",
        "/api/dashboard/guilds/{guild_id}/home-widgets" => get(widgets::read), name = "home_widgets",
    }
}
