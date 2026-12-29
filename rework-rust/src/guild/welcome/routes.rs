//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}`.
use runique::prelude::*;

use super::{message_changes, messages, thread, thread_changes};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/announcement" => get(messages::read).patch(message_changes::change), name = "welcome_messages",
        "/api/dashboard/guilds/{guild_id}/welcome-thread" => get(thread::read).patch(thread_changes::configure), name = "welcome_thread",
        "/api/dashboard/guilds/{guild_id}/welcome-thread/steps" => put(thread_changes::save_steps), name = "welcome_thread_steps",
        "/api/dashboard/guilds/{guild_id}/welcome-thread/pages" => put(thread_changes::save_pages), name = "welcome_thread_pages",
    }
}
