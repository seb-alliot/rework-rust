use super::{health_db, health_redis};
use base::bot::relay::forward_to_bot;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/health/db" => get(health_db), name = "health_db",
        "/health/redis" => get(health_redis), name = "health_redis",

        // Only the bot knows its Discord gateway.
        "/health" => get(forward_to_bot), name = "health",
        "/health/discord" => get(forward_to_bot), name = "health_discord",
    }
}
