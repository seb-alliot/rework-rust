//! The addresses this crate answers, under `/dashboard/{guild_id}/events`.
use runique::prelude::*;

use super::{create_event, delete_event, events};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/events" => page(events).post(create_event), name = "server_events",
        "/dashboard/{guild_id}/events/{event_id}/delete" => post(delete_event), name = "server_event_removal",
    }
}
