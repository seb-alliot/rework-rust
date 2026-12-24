//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/ranked`.
use runique::prelude::*;

use super::{
    change_settings, events, global_ranking, inactivity_decay, ladder_impact, leaderboard,
    member_sheet, tier_roles,
};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/ranked/config" => patch(change_settings::change), name = "ranked_settings",
        "/api/dashboard/guilds/{guild_id}/ranked/events" => get(events::read).post(events::add), name = "ranked_events",
        "/api/dashboard/guilds/{guild_id}/ranked/events/{event_id}" => delete(events::cancel), name = "ranked_event",
        "/api/dashboard/guilds/{guild_id}/ranked/ladder/impact" => post(ladder_impact::read), name = "ranked_ladder_impact",
        "/api/dashboard/guilds/{guild_id}/ranked/leaderboard" => get(leaderboard::read), name = "ranked_leaderboard",
        "/api/dashboard/guilds/{guild_id}/ranked/global" => get(global_ranking::read), name = "ranked_global_leaderboard",
        "/api/dashboard/guilds/{guild_id}/ranked/members/{user_id}" => get(member_sheet::read), name = "ranked_member",
        // These two aren't tiers.
        "/api/dashboard/guilds/{guild_id}/ranked/tier-roles/provision" => post(forward_to_bot), name = "ranked_tier_roles_provision",
        "/api/dashboard/guilds/{guild_id}/ranked/tier-roles/sync" => get(forward_to_bot).post(forward_to_bot), name = "ranked_tier_roles_sync",
        "/api/dashboard/guilds/{guild_id}/ranked/tier-roles/{tier_key}" => put(tier_roles::link).delete(tier_roles::unlink), name = "ranked_tier_role",
        // Running the pass writes the roles on Discord: the bot keeps `ranked/decay/run`.
        "/api/dashboard/guilds/{guild_id}/ranked/decay/preview" => get(inactivity_decay::read), name = "ranked_decay_preview",
    }
}
