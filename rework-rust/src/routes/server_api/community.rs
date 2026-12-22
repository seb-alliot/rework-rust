//! `/api/dashboard/guilds/{guild_id}/events`, `…/custom-forms`, `…/leveling`,
//! `…/giveaways` and `…/fun`: what a community does together.
use crate::{
    bot::relay::forward_to_bot,
    guild::{
        custom_forms, events, fun, giveaways,
        leveling::{role_rewards, seasons},
    },
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/events" => get(events::reading::read).post(forward_to_bot), name = "events",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}" => get(events::reading::read_one).patch(forward_to_bot).delete(forward_to_bot), name = "event",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/stats" => get(events::statistics::read), name = "event_stats",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/registrations/{user_id}" => delete(events::registrations::remove), name = "event_registration",
        "/api/dashboard/guilds/{guild_id}/custom-forms" => get(custom_forms::read).post(custom_forms::create), name = "custom_forms",
        // Changing or removing a form redraws the recruitment panels on Discord.
        "/api/dashboard/guilds/{guild_id}/custom-forms/{form_id}" => get(custom_forms::read_one).patch(forward_to_bot).delete(forward_to_bot), name = "custom_form",
        "/api/dashboard/guilds/{guild_id}/custom-forms/{form_id}/duplicate" => post(custom_forms::duplicate), name = "custom_form_copy",
        "/api/dashboard/guilds/{guild_id}/leveling/rewards" => post(role_rewards::add), name = "level_rewards",
        "/api/dashboard/guilds/{guild_id}/leveling/rewards/{reward_id}" => delete(role_rewards::remove), name = "level_reward",
        // Changing the games posts in their channels: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/fun" => get(fun::read).patch(forward_to_bot), name = "fun",
        "/api/dashboard/guilds/{guild_id}/fun/confessions" => get(fun::confessions::read), name = "fun_confessions",
        "/api/dashboard/guilds/{guild_id}/giveaways/items" => get(giveaways::prize_items::read), name = "giveaway_prize_items",
        // The bot checks what a template or a saved configuration holds.
        "/api/dashboard/guilds/{guild_id}/giveaways/templates/{template_id}" => delete(giveaways::templates::remove).put(forward_to_bot), name = "giveaway_template",
        "/api/dashboard/guilds/{guild_id}/giveaways/config/presets/{preset_id}" => delete(giveaways::saved_settings::remove).put(forward_to_bot), name = "giveaway_saved_settings",

        // Planning and running a season read every member's experience: the bot keeps them.
        "/api/dashboard/guilds/{guild_id}/seasons/{season_id}" => patch(forward_to_bot).delete(seasons::remove), name = "leveling_season",
    }
}
