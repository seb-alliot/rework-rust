//! `/api/dashboard/guilds/{guild_id}/welcome-experiments`, `…/news` and
//! `…/social-follows`: the A/B tests of the welcome, the articles the server
//! publishes and what it follows elsewhere.
use crate::{
    bot::relay::forward_to_bot,
    guild::{campaigns, news, social_follows, welcome, welcome_experiments},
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

        // Publishing posts on Discord, following asks the service: the bot keeps the writes.
        "/api/dashboard/guilds/{guild_id}/news" => get(news::read).post(forward_to_bot), name = "news",
        "/api/dashboard/guilds/{guild_id}/news/category-configs" => get(news::read_category_channels).post(forward_to_bot), name = "news_category_channels",
        "/api/dashboard/guilds/{guild_id}/social-follows" => get(social_follows::read), name = "social_follows",

        "/api/dashboard/guilds/{guild_id}/campaigns" => get(campaigns::read).post(forward_to_bot), name = "campaigns",
        "/api/dashboard/guilds/{guild_id}/campaigns/{campaign_id}/report" => get(campaigns::read_report), name = "campaign_report",
    }
}
