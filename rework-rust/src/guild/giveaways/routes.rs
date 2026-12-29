//! The addresses this crate answers.
use runique::prelude::*;

use super::{
    draws, listing, prize_items, public_page, saved_settings, settings, settings_changes, templates,
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/giveaways/items" => get(prize_items::read), name = "giveaway_prize_items",
        "/api/dashboard/guilds/{guild_id}/giveaways/templates" => get(templates::read).post(templates::add), name = "giveaway_templates",
        "/api/dashboard/guilds/{guild_id}/giveaways/templates/{template_id}" => put(templates::change).delete(templates::remove), name = "giveaway_template",
        "/api/dashboard/guilds/{guild_id}/giveaways/config" => get(settings::read).put(settings_changes::save), name = "giveaway_settings",
        "/api/dashboard/guilds/{guild_id}/giveaways/config/presets" => get(saved_settings::read).post(saved_settings::add), name = "giveaway_saved_settings_list",
        "/api/dashboard/guilds/{guild_id}/giveaways/config/presets/{preset_id}" => put(saved_settings::change).delete(saved_settings::remove), name = "giveaway_saved_settings",
        "/api/dashboard/guilds/{guild_id}/giveaways" => get(listing::read).post(draws::launch), name = "giveaways",
        "/api/dashboard/guilds/{guild_id}/giveaways/{giveaway_id}" => delete(draws::remove), name = "giveaway",
        "/api/dashboard/guilds/{guild_id}/giveaways/blocked/{user_id}" => put(draws::block).delete(draws::let_back_in), name = "giveaway_blocked_member",
        "/api/dashboard/guilds/{guild_id}/giveaways/{giveaway_id}/participants" => get(draws::list_entrants), name = "giveaway_entrants",
        "/api/dashboard/guilds/{guild_id}/giveaways/{giveaway_id}/participants/{user_id}" => delete(draws::remove_entrant), name = "giveaway_entrant",
        "/api/dashboard/guilds/{guild_id}/giveaways/{giveaway_id}/end" => post(draws::end), name = "giveaway_end",
        "/api/dashboard/guilds/{guild_id}/giveaways/{giveaway_id}/reroll" => post(draws::draw_again), name = "giveaway_reroll",
        "/api/public/guilds/{guild_id}/giveaways" => get(public_page::read), name = "public_giveaways",
        "/api/public/guilds/{guild_id}/giveaways/{giveaway_id}" => get(public_page::read_one), name = "public_giveaway",
    }
}
