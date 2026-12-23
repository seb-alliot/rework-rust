//! `/api/dashboard/guilds/{guild_id}/welcome-experiments`, `…/regulation`,
//! `…/news` and `…/social-follows`: the A/B tests of the welcome, the rules of
//! the server, the articles it publishes and what it follows elsewhere.
use crate::{
    bot::relay::forward_to_bot,
    guild::{
        campaigns, moderation::regulation::article_changes, news, social_follows, welcome,
        welcome_experiments,
    },
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/announcement" => get(welcome::messages::read).patch(forward_to_bot), name = "welcome_messages",
        "/api/dashboard/guilds/{guild_id}/welcome-thread" => get(welcome::thread::read).patch(forward_to_bot), name = "welcome_thread",
        "/api/dashboard/guilds/{guild_id}/welcome-experiments" => get(welcome_experiments::read).post(welcome_experiments::create), name = "welcome_experiments",
        "/api/dashboard/guilds/{guild_id}/welcome-experiments/{experiment_id}" => patch(welcome_experiments::change).delete(welcome_experiments::remove), name = "welcome_experiment",
        "/api/dashboard/guilds/{guild_id}/welcome-experiments/{experiment_id}/results" => get(welcome_experiments::read_results), name = "welcome_experiment_results",
        "/api/dashboard/guilds/{guild_id}/welcome-experiments/{experiment_id}/start" => post(welcome_experiments::start), name = "welcome_experiment_start",
        "/api/dashboard/guilds/{guild_id}/welcome-experiments/{experiment_id}/stop" => post(welcome_experiments::stop), name = "welcome_experiment_stop",
        "/api/dashboard/guilds/{guild_id}/welcome-experiments/{experiment_id}/ship" => post(welcome_experiments::ship), name = "welcome_experiment_ship",

        // `POST …/regulation/publish` writes on Discord: it isn't here, and goes to the bot.
        "/api/dashboard/guilds/{guild_id}/regulation/articles" => post(article_changes::add), name = "regulation_articles",
        "/api/dashboard/guilds/{guild_id}/regulation/articles/reorder" => patch(article_changes::reorder), name = "regulation_articles_order",
        "/api/dashboard/guilds/{guild_id}/regulation/articles/{article_id}" => patch(article_changes::change).delete(article_changes::remove), name = "regulation_article",

        // Publishing posts on Discord: the bot keeps the writes.
        "/api/dashboard/guilds/{guild_id}/news" => get(news::read).post(forward_to_bot), name = "news",
        "/api/dashboard/guilds/{guild_id}/news/category-configs" => get(news::read_category_channels).post(forward_to_bot), name = "news_category_channels",
        "/api/dashboard/guilds/{guild_id}/social-follows" => get(social_follows::read), name = "social_follows",
        // Following a YouTube channel, a streamer or a GitHub repository asks the service
        // with the bot's keys: these addresses aren't here, and go to it.
        "/api/dashboard/guilds/{guild_id}/social-follows/youtube/{follow_id}" => delete(social_follows::unfollowing::youtube), name = "youtube_follow",
        "/api/dashboard/guilds/{guild_id}/social-follows/twitch/{follow_id}" => delete(social_follows::unfollowing::twitch), name = "twitch_follow",
        "/api/dashboard/guilds/{guild_id}/social-follows/github/{follow_id}" => delete(social_follows::unfollowing::github), name = "github_follow",
        "/api/dashboard/guilds/{guild_id}/social-follows/huggingface" => post(social_follows::hugging_face_changes::save), name = "hugging_face_follows",
        "/api/dashboard/guilds/{guild_id}/social-follows/huggingface/{follow_id}" => delete(social_follows::unfollowing::hugging_face), name = "hugging_face_follow",

        "/api/dashboard/guilds/{guild_id}/campaigns" => get(campaigns::read).post(campaigns::changes::create), name = "campaigns",
        // Counting the audience takes every member of the server: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/campaigns/audience-preview" => post(forward_to_bot), name = "campaign_audience_preview",
        "/api/dashboard/guilds/{guild_id}/campaigns/{campaign_id}" => patch(campaigns::changes::change).delete(campaigns::changes::remove), name = "campaign",
        "/api/dashboard/guilds/{guild_id}/campaigns/{campaign_id}/status" => post(campaigns::changes::change_status), name = "campaign_status",
        "/api/dashboard/guilds/{guild_id}/campaigns/{campaign_id}/report" => get(campaigns::read_report), name = "campaign_report",
    }
}
