//! `/api/dashboard/guilds/{guild_id}/events`, `…/custom-forms`, `…/leveling`,
//! `…/seasons`, `…/clans`, `…/giveaways`, `…/fun`, `…/birthdays`,
//! `…/reputation`, `…/suggestions`, `…/starboard`, `…/reaction-roles` and
//! `…/tournaments`: what a community does together.
use crate::{
    bot::relay::forward_to_bot,
    guild::{
        birthdays, clans, custom_forms, events, fun, giveaways,
        leveling::{self, curve_impact, role_rewards, season_reading, seasons},
        reaction_roles, reputation, starboard, suggestions, tournaments,
    },
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/events" => get(events::reading::read).post(forward_to_bot), name = "events",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}" => get(events::reading::read_one).patch(forward_to_bot).delete(forward_to_bot), name = "event",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/stats" => get(events::statistics::read), name = "event_stats",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/registrations" => get(events::registrations::read), name = "event_registrations",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/registrations/{user_id}" => delete(events::registrations::remove), name = "event_registration",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/tournament" => get(events::tournament::read), name = "event_tournament",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/tournament/generate" => post(events::tournament::generate), name = "event_tournament_generate",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/tournament/reset" => post(events::tournament::reset), name = "event_tournament_reset",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/tournament/swap" => post(events::tournament::swap), name = "event_tournament_swap",
        "/api/dashboard/guilds/{guild_id}/events/{event_id}/tournament/matches/{stage}/{round}/{position}" => put(events::tournament::report).delete(events::tournament::clear), name = "event_tournament_match",
        "/api/dashboard/guilds/{guild_id}/custom-forms" => get(custom_forms::read).post(custom_forms::create), name = "custom_forms",
        // Changing or removing a form redraws the recruitment panels on Discord.
        "/api/dashboard/guilds/{guild_id}/custom-forms/{form_id}" => get(custom_forms::read_one).patch(forward_to_bot).delete(forward_to_bot), name = "custom_form",
        "/api/dashboard/guilds/{guild_id}/custom-forms/{form_id}/duplicate" => post(custom_forms::duplicate), name = "custom_form_copy",
        // Saving the settings may write every member's level and roles: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/leveling" => get(leveling::settings::read).patch(forward_to_bot), name = "leveling",
        "/api/dashboard/guilds/{guild_id}/leveling/leaderboard" => get(leveling::leaderboard::read), name = "leveling_leaderboard",
        "/api/dashboard/guilds/{guild_id}/clans/bets" => get(clans::bets::read), name = "clan_bets",
        "/api/dashboard/guilds/{guild_id}/leveling/rewards" => post(role_rewards::add), name = "level_rewards",
        "/api/dashboard/guilds/{guild_id}/leveling/rewards/{reward_id}" => delete(role_rewards::remove), name = "level_reward",
        // Changing the games posts in their channels: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/fun" => get(fun::read).patch(forward_to_bot), name = "fun",
        "/api/dashboard/guilds/{guild_id}/fun/confessions" => get(fun::confessions::read), name = "fun_confessions",
        "/api/dashboard/guilds/{guild_id}/fun/emoji-riddles" => get(fun::emoji_riddles::read).post(fun::emoji_riddles::add), name = "fun_emoji_riddles",
        "/api/dashboard/guilds/{guild_id}/fun/emoji-riddles/{riddle_id}" => patch(fun::emoji_riddles::change).delete(fun::emoji_riddles::remove), name = "fun_emoji_riddle",
        "/api/dashboard/guilds/{guild_id}/giveaways/items" => get(giveaways::prize_items::read), name = "giveaway_prize_items",
        "/api/dashboard/guilds/{guild_id}/giveaways/templates" => get(giveaways::templates::read).post(giveaways::templates::add), name = "giveaway_templates",
        "/api/dashboard/guilds/{guild_id}/leveling/curve-impact" => get(curve_impact::read), name = "leveling_curve_impact",
        "/api/dashboard/guilds/{guild_id}/giveaways/templates/{template_id}" => put(giveaways::templates::change).delete(giveaways::templates::remove), name = "giveaway_template",
        // Saving the settings rewrites the announcements on Discord: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/giveaways/config" => get(giveaways::settings::read).put(forward_to_bot), name = "giveaway_settings",
        "/api/dashboard/guilds/{guild_id}/giveaways/config/presets" => get(giveaways::saved_settings::read).post(giveaways::saved_settings::add), name = "giveaway_saved_settings_list",
        "/api/dashboard/guilds/{guild_id}/giveaways/config/presets/{preset_id}" => put(giveaways::saved_settings::change).delete(giveaways::saved_settings::remove), name = "giveaway_saved_settings",

        // Planning and running a season read every member's experience: the bot keeps them.
        "/api/dashboard/guilds/{guild_id}/seasons" => get(season_reading::read).post(forward_to_bot), name = "leveling_seasons",
        "/api/dashboard/guilds/{guild_id}/seasons/{season_id}/leaderboard" => get(season_reading::read_leaderboard), name = "leveling_season_leaderboard",
        "/api/dashboard/guilds/{guild_id}/seasons/{season_id}" => patch(forward_to_bot).delete(seasons::remove), name = "leveling_season",

        "/api/dashboard/guilds/{guild_id}/birthdays" => get(birthdays::read), name = "birthdays",
        "/api/dashboard/guilds/{guild_id}/reputation" => get(reputation::overview::read), name = "reputation",
        "/api/dashboard/guilds/{guild_id}/reputation/config" => patch(reputation::settings::change), name = "reputation_settings",
        "/api/dashboard/guilds/{guild_id}/reputation/votes" => get(reputation::votes::read), name = "reputation_votes",
        "/api/dashboard/guilds/{guild_id}/suggestions" => get(suggestions::overview::read), name = "suggestions",
        "/api/dashboard/guilds/{guild_id}/suggestions/list" => get(suggestions::history::read), name = "suggestion_list",
        // Saving the settings rewrites the messages on Discord: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/starboard" => get(starboard::overview::read).patch(forward_to_bot), name = "starboard",
        "/api/dashboard/guilds/{guild_id}/starboard/entries" => get(starboard::gallery::read), name = "starboard_entries",
        // Starting a draw, posting a menu and running a tournament write on Discord: the bot keeps them.
        "/api/dashboard/guilds/{guild_id}/giveaways" => get(giveaways::listing::read).post(forward_to_bot), name = "giveaways",
        "/api/dashboard/guilds/{guild_id}/reaction-roles" => get(reaction_roles::menus::read).post(forward_to_bot), name = "reaction_roles",
        "/api/dashboard/guilds/{guild_id}/reaction-roles/presets/{key}" => get(reaction_roles::presets::read), name = "reaction_role_preset",
        "/api/dashboard/guilds/{guild_id}/tournaments" => get(tournaments::listing::read).post(forward_to_bot), name = "tournaments",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}" => get(tournaments::sheet::read).patch(forward_to_bot).delete(forward_to_bot), name = "tournament",
        "/api/dashboard/guilds/{guild_id}/tournaments/{tournament_id}/history" => get(tournaments::history::read), name = "tournament_history",
    }
}
