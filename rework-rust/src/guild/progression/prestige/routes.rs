//! The addresses this crate answers.
use runique::prelude::*;

use super::{
    announcement_channel, change_settings, events, global_ranking,
    inactivity_decay::{self, pass},
    ladder_impact, leaderboard, member_points, member_sheet, overview, public_ranking,
    tier_roles::{self, catch_up, making, removing},
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/ranked" => get(overview::read), name = "ranked",
        "/api/dashboard/guilds/{guild_id}/ranked/announce-channel" => post(announcement_channel::make), name = "ranked_announcement_channel",
        "/api/dashboard/guilds/{guild_id}/ranked/config" => patch(change_settings::change), name = "ranked_settings",
        "/api/dashboard/guilds/{guild_id}/ranked/events" => get(events::read).post(events::add), name = "ranked_events",
        "/api/dashboard/guilds/{guild_id}/ranked/events/{event_id}" => delete(events::cancel), name = "ranked_event",
        "/api/dashboard/guilds/{guild_id}/ranked/ladder/impact" => post(ladder_impact::read), name = "ranked_ladder_impact",
        "/api/dashboard/guilds/{guild_id}/ranked/leaderboard" => get(leaderboard::read), name = "ranked_leaderboard",
        "/api/dashboard/guilds/{guild_id}/ranked/global" => get(global_ranking::read), name = "ranked_global_leaderboard",
        "/api/dashboard/guilds/{guild_id}/ranked/members/{user_id}" => get(member_sheet::read), name = "ranked_member",
        "/api/dashboard/guilds/{guild_id}/ranked/members/{user_id}/adjust" => post(member_points::adjust), name = "ranked_member_points",
        "/api/dashboard/guilds/{guild_id}/ranked/tier-roles" => delete(removing::remove_all), name = "ranked_tier_roles",
        // These two aren't tiers.
        "/api/dashboard/guilds/{guild_id}/ranked/tier-roles/provision" => post(making::make), name = "ranked_tier_roles_provision",
        "/api/dashboard/guilds/{guild_id}/ranked/tier-roles/sync" => get(catch_up::read).post(catch_up::change), name = "ranked_tier_roles_sync",
        "/api/dashboard/guilds/{guild_id}/ranked/tier-roles/{tier_key}" => put(tier_roles::link).delete(tier_roles::unlink), name = "ranked_tier_role",
        "/api/dashboard/guilds/{guild_id}/ranked/decay/preview" => get(inactivity_decay::read), name = "ranked_decay_preview",
        "/api/dashboard/guilds/{guild_id}/ranked/decay/run" => post(pass::run), name = "ranked_decay_pass",
        "/api/public/guilds/{guild_id}/ranked" => get(public_ranking::read), name = "public_ranked",
    }
}
