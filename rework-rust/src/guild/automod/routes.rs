//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}`.
use runique::prelude::*;

use super::{discord_triggers, emoji_bans, filters, nickname_moderation, tag_automod};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        // Saving the filters copies them to Discord: the bot does it.
        "/api/dashboard/guilds/{guild_id}/automod" => get(filters::read).patch(forward_to_bot), name = "automod",
        "/api/dashboard/guilds/{guild_id}/automod/discord-events" => get(discord_triggers::read), name = "automod_discord_events",
        "/api/dashboard/guilds/{guild_id}/emoji-bans" => get(emoji_bans::read).post(emoji_bans::add), name = "emoji_bans",
        // `emoji-bans/search`, which the bot answers, has the shape of a rule's address.
        "/api/dashboard/guilds/{guild_id}/emoji-bans/{id}" => delete(emoji_bans::remove).get(forward_to_bot), name = "emoji_ban",
        "/api/dashboard/guilds/{guild_id}/tag-automod" => get(tag_automod::overview::read), name = "tag_automod",
        "/api/dashboard/guilds/{guild_id}/tag-automod/search" => get(tag_automod::servers::read_found), name = "tag_automod_search",
        "/api/dashboard/guilds/{guild_id}/tag-automod/events" => get(tag_automod::events::read), name = "tag_automod_events",
        "/api/dashboard/guilds/{guild_id}/aegis" => get(forward_to_bot), name = "aegis",
        "/api/dashboard/guilds/{guild_id}/nickname-moderation" => get(nickname_moderation::read).patch(forward_to_bot), name = "nickname_moderation",
    }
}
