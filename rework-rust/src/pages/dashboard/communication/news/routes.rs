//! The addresses this crate answers, under `/dashboard/{guild_id}/news`.
use runique::prelude::*;

use super::{change_article, create_article, link_category, news, unlink_category};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/news" => page(news), name = "server_news",
        "/dashboard/{guild_id}/news/{tab}" => page(news), name = "server_news_tab",
        "/dashboard/{guild_id}/news/articles/new" => post(create_article), name = "server_news_create_article",
        "/dashboard/{guild_id}/news/articles/{article_id}/{deed}" => post(change_article), name = "server_news_change_article",
        "/dashboard/{guild_id}/news/configs/new" => post(link_category), name = "server_news_link_category",
        "/dashboard/{guild_id}/news/configs/{link_id}/remove" => post(unlink_category), name = "server_news_unlink_category",
    }
}
