//! The addresses this crate answers, under `/dashboard/{guild_id}/leveling`.
use runique::prelude::*;

use super::{
    add_reward, change_resync, create_channel, create_channel_at_start, draw_multipliers,
    member_levels, plan_boost, read_resync, remove_reward, resume, save, stop_boost,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/leveling" => page(member_levels).post(save), name = "server_leveling",
        "/dashboard/{guild_id}/leveling/{tab}" => page(member_levels).post(save), name = "server_leveling_tab",
        "/dashboard/{guild_id}/leveling/annonces/channel" => post(create_channel), name = "server_leveling_channel",
        "/dashboard/{guild_id}/leveling/gains/boosts" => post(plan_boost), name = "server_leveling_boosts",
        "/dashboard/{guild_id}/leveling/gains/boosts/{boost_id}/stop" => post(stop_boost), name = "server_leveling_boost_stop",
        "/dashboard/{guild_id}/leveling/gains/multipliers" => page(draw_multipliers), name = "server_leveling_multipliers",
        "/dashboard/{guild_id}/leveling/module/resume" => post(resume), name = "server_leveling_resume",
        "/dashboard/{guild_id}/leveling/presets/channel" => post(create_channel_at_start), name = "server_leveling_presets_channel",
        "/dashboard/{guild_id}/leveling/progression/resync-progress" => page(read_resync), name = "server_leveling_resync_progress",
        "/dashboard/{guild_id}/leveling/progression/resync/{deed}" => post(change_resync), name = "server_leveling_resync",
        "/dashboard/{guild_id}/leveling/progression/rewards" => post(add_reward), name = "server_leveling_rewards",
        "/dashboard/{guild_id}/leveling/progression/rewards/{reward_id}/delete" => post(remove_reward), name = "server_leveling_reward_delete",
    }
}
