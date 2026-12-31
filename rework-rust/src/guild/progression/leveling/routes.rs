//! The addresses this crate answers.
use runique::prelude::*;

use super::{announcement_channel, boosts, ranking_import, settings, settings_changes};
use crate::{
    levels::{curve_impact, leaderboard, public_leaderboard, role_catch_up, role_rewards},
    ranked_seasons::{season_closing, season_opening, season_planning, season_reading, seasons},
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/leveling" => get(settings::read).patch(settings_changes::change), name = "leveling",
        "/api/dashboard/guilds/{guild_id}/leveling/leaderboard" => get(leaderboard::read), name = "leveling_leaderboard",
        "/api/dashboard/guilds/{guild_id}/leveling/rewards" => post(role_rewards::add), name = "level_rewards",
        "/api/dashboard/guilds/{guild_id}/leveling/rewards/{reward_id}" => delete(role_rewards::remove), name = "level_reward",
        "/api/dashboard/guilds/{guild_id}/leveling/curve-impact" => get(curve_impact::read), name = "leveling_curve_impact",
        "/api/dashboard/guilds/{guild_id}/leveling/boosts" => get(boosts::read).post(boosts::plan), name = "xp_boosts",
        "/api/dashboard/guilds/{guild_id}/leveling/boosts/{boost_id}" => delete(boosts::stop), name = "xp_boost",
        "/api/dashboard/guilds/{guild_id}/leveling/role-resync" => get(role_catch_up::read).post(role_catch_up::change), name = "level_roles_catch_up",
        "/api/dashboard/guilds/{guild_id}/leveling/level-up-channel" => post(announcement_channel::make), name = "level_up_channel",
        "/api/dashboard/guilds/{guild_id}/leveling/import" => post(ranking_import::import), name = "level_ranking_import",
        "/api/dashboard/guilds/{guild_id}/seasons" => get(season_reading::read).post(season_planning::plan), name = "leveling_seasons",
        "/api/dashboard/guilds/{guild_id}/seasons/{season_id}/leaderboard" => get(season_reading::read_leaderboard), name = "leveling_season_leaderboard",
        "/api/dashboard/guilds/{guild_id}/seasons/{season_id}" => patch(season_planning::change).delete(seasons::remove), name = "leveling_season",
        "/api/dashboard/guilds/{guild_id}/seasons/{season_id}/start" => post(season_opening::start), name = "leveling_season_start",
        "/api/dashboard/guilds/{guild_id}/seasons/{season_id}/end" => post(season_closing::end), name = "leveling_season_end",
        "/api/dashboard/guilds/{guild_id}/seasons/{season_id}/rewards/retry" => post(season_closing::missing_rewards::give_again), name = "leveling_season_rewards_retry",
        "/api/public/guilds/{guild_id}/leveling" => get(public_leaderboard::read), name = "public_leveling",
    }
}
