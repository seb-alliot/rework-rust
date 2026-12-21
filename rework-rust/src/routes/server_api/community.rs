//! `/api/dashboard/guilds/{guild_id}/events`: what a community does together.
use crate::guild::events;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/stats" => get(events::statistics::read), name = "event_stats",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/registrations/{user_id}" => delete(events::registrations::remove), name = "event_registration",
    }
}
