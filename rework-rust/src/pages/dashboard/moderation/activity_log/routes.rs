//! The addresses this crate answers.
use runique::prelude::*;

use super::activity_log;
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/activity" => page(activity_log), name = "server_activity",
    }
}
