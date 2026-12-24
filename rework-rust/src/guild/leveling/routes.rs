//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}`.
use runique::prelude::*;

use super::settings;
use crate::{
    levels::{curve_impact, leaderboard, role_rewards},
    ranked_seasons::{season_reading, seasons},
};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        // Saving the settings may write every member's level and roles: the bot keeps it.
        "/api/dashboard/guilds/{guild_id}/leveling" => get(settings::read).patch(forward_to_bot), name = "leveling",
        "/api/dashboard/guilds/{guild_id}/leveling/leaderboard" => get(leaderboard::read), name = "leveling_leaderboard",
        "/api/dashboard/guilds/{guild_id}/leveling/rewards" => post(role_rewards::add), name = "level_rewards",
        "/api/dashboard/guilds/{guild_id}/leveling/rewards/{reward_id}" => delete(role_rewards::remove), name = "level_reward",
        "/api/dashboard/guilds/{guild_id}/leveling/curve-impact" => get(curve_impact::read), name = "leveling_curve_impact",
        // Planning and running a season read every member's experience: the bot keeps them.
        "/api/dashboard/guilds/{guild_id}/seasons" => get(season_reading::read).post(forward_to_bot), name = "leveling_seasons",
        "/api/dashboard/guilds/{guild_id}/seasons/{season_id}/leaderboard" => get(season_reading::read_leaderboard), name = "leveling_season_leaderboard",
        "/api/dashboard/guilds/{guild_id}/seasons/{season_id}" => patch(forward_to_bot).delete(seasons::remove), name = "leveling_season",
    }
}
