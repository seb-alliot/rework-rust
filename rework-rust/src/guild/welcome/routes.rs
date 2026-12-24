//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}`.
use runique::prelude::*;

use super::{messages, thread};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/announcement" => get(messages::read).patch(forward_to_bot), name = "welcome_messages",
        "/api/dashboard/guilds/{guild_id}/welcome-thread" => get(thread::read).patch(forward_to_bot), name = "welcome_thread",
    }
}
