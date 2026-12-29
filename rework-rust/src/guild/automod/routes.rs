//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}`.
use runique::prelude::*;

use super::{
    aegis, banned_words, discord_triggers, emoji_bans, filter_changes, filters,
    nickname_moderation, rule_simulation, tag_automod,
};
use base_bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/automod" => get(filters::read).patch(filter_changes::send), name = "automod",
        // Those about scams go on to the bot.
        "/api/dashboard/guilds/{guild_id}/automod/simulate" => post(rule_simulation::send), name = "automod_simulation",
        "/api/dashboard/guilds/{guild_id}/automod/discord-events" => get(discord_triggers::read), name = "automod_discord_events",
        "/api/dashboard/guilds/{guild_id}/emoji-bans" => get(emoji_bans::read).post(emoji_bans::add), name = "emoji_bans",
        "/api/dashboard/guilds/{guild_id}/emoji-bans/search" => get(emoji_bans::other_servers::read_found), name = "emoji_bans_search",
        "/api/dashboard/guilds/{guild_id}/emoji-bans/sources/{source_id}" => get(emoji_bans::other_servers::read_assets), name = "emoji_bans_source",
        "/api/dashboard/guilds/{guild_id}/emoji-bans/{id}" => delete(emoji_bans::remove), name = "emoji_ban",
        "/api/dashboard/guilds/{guild_id}/banned-words" => get(banned_words::read).post(banned_words::send_word), name = "banned_words",
        "/api/dashboard/guilds/{guild_id}/banned-words/{word_id}" => patch(banned_words::send_switch).delete(banned_words::send_removal), name = "banned_word",
        "/api/dashboard/guilds/{guild_id}/tag-automod" => get(tag_automod::overview::read), name = "tag_automod",
        "/api/dashboard/guilds/{guild_id}/tag-automod/search" => get(tag_automod::servers::read_found), name = "tag_automod_search",
        "/api/dashboard/guilds/{guild_id}/tag-automod/events" => get(tag_automod::events::read), name = "tag_automod_events",
        // Whether AegisAI answers, and its queue, are in the bot's memory.
        "/api/dashboard/guilds/{guild_id}/aegis" => get(forward_to_bot).patch(aegis::send), name = "aegis",
        "/api/dashboard/guilds/{guild_id}/aegis/detections" => get(aegis::detections::read), name = "aegis_detections",
        "/api/dashboard/guilds/{guild_id}/aegis/detections/{detection_id}/{verdict}" => post(aegis::detections::send_verdict), name = "aegis_verdict",
        "/api/dashboard/guilds/{guild_id}/nickname-moderation" => get(nickname_moderation::read).patch(nickname_moderation::changes::send), name = "nickname_moderation",
    }
}
