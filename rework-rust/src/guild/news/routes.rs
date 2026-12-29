//! The addresses this crate answers.
use runique::prelude::*;

use super::{articles, changes, read, read_category_channels, read_public, rss};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/public/guilds/{guild_id}/news" => get(read_public), name = "public_news",
        "/api/public/rss/{guild_id}" => get(rss::read), name = "news_feed",
        "/api/public/rss/{guild_id}/{category}" => get(rss::read), name = "news_category_feed",
        "/api/public/rss/{guild_id}/{category}/{subcategory}" => get(rss::read), name = "news_subcategory_feed",
        "/api/dashboard/guilds/{guild_id}/news" => get(read).post(articles::create), name = "news",
        "/api/dashboard/guilds/{guild_id}/news/{article_id}" => patch(articles::change).delete(articles::remove), name = "news_article",
        "/api/dashboard/guilds/{guild_id}/news/category-configs" => get(read_category_channels).post(changes::save_link), name = "news_category_channels",
        "/api/dashboard/guilds/{guild_id}/news/category-configs/{link_id}" => delete(changes::remove_link), name = "news_category_channel",
    }
}
