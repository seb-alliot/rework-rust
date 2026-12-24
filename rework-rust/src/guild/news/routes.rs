//! The addresses this crate answers.
use runique::prelude::*;

use super::{read, read_category_channels, read_public};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/public/guilds/{guild_id}/news" => get(read_public), name = "public_news",
        // Publishing posts on Discord: the bot keeps the writes.
        "/api/dashboard/guilds/{guild_id}/news" => get(read).post(forward_to_bot), name = "news",
        "/api/dashboard/guilds/{guild_id}/news/category-configs" => get(read_category_channels).post(forward_to_bot), name = "news_category_channels",
    }
}
