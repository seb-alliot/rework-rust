//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/giveaways`.
use runique::prelude::*;

use super::{listing, prize_items, saved_settings, settings, templates};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/giveaways/items" => get(prize_items::read), name = "giveaway_prize_items",
        "/api/dashboard/guilds/{guild_id}/giveaways/templates" => get(templates::read).post(templates::add), name = "giveaway_templates",
        "/api/dashboard/guilds/{guild_id}/giveaways/templates/{template_id}" => put(templates::change).delete(templates::remove), name = "giveaway_template",
        // Saving the settings rewrites the announcements on Discord: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/giveaways/config" => get(settings::read).put(forward_to_bot), name = "giveaway_settings",
        "/api/dashboard/guilds/{guild_id}/giveaways/config/presets" => get(saved_settings::read).post(saved_settings::add), name = "giveaway_saved_settings_list",
        "/api/dashboard/guilds/{guild_id}/giveaways/config/presets/{preset_id}" => put(saved_settings::change).delete(saved_settings::remove), name = "giveaway_saved_settings",
        // Starting a draw and posting a menu write on Discord: the bot keeps them.
        "/api/dashboard/guilds/{guild_id}/giveaways" => get(listing::read).post(forward_to_bot), name = "giveaways",
    }
}
