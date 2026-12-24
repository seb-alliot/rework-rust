//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/social-follows`.
use runique::prelude::*;

use super::{hugging_face_changes, read, unfollowing};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/social-follows" => get(read), name = "social_follows",
        // Following a YouTube channel, a streamer or a GitHub repository asks the service
        // with the bot's keys: these addresses aren't here, and go to it.
        "/api/dashboard/guilds/{guild_id}/social-follows/youtube/{follow_id}" => delete(unfollowing::youtube), name = "youtube_follow",
        "/api/dashboard/guilds/{guild_id}/social-follows/twitch/{follow_id}" => delete(unfollowing::twitch), name = "twitch_follow",
        "/api/dashboard/guilds/{guild_id}/social-follows/github/{follow_id}" => delete(unfollowing::github), name = "github_follow",
        "/api/dashboard/guilds/{guild_id}/social-follows/huggingface" => post(hugging_face_changes::save), name = "hugging_face_follows",
        "/api/dashboard/guilds/{guild_id}/social-follows/huggingface/{follow_id}" => delete(unfollowing::hugging_face), name = "hugging_face_follow",
    }
}
