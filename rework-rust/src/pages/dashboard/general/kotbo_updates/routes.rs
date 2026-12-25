//! The addresses this crate answers, under `/dashboard/{guild_id}/updates`.
use runique::prelude::*;

use super::{updates, writes};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/updates" => page(updates), name = "server_updates",
        "/dashboard/{guild_id}/updates/channel" => post(writes::choose_channel), name = "server_updates_channel",
        "/dashboard/{guild_id}/updates/{update_id}/vote" => post(writes::vote), name = "server_updates_vote",
        "/dashboard/{guild_id}/updates/{update_id}/feedback" => post(writes::leave_feedback), name = "server_updates_feedback",
    }
}
