//! The addresses this crate answers, under `/dashboard/{guild_id}/quests`.
use runique::prelude::*;

use super::{quests, writes};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/quests" => page(quests), name = "server_quests",
        "/dashboard/{guild_id}/quests/rewards/line" => page(writes::new_reward), name = "server_quests_new_reward",
        "/dashboard/{guild_id}/quests/save/{quest_id}" => post(writes::save), name = "server_quest_save",
        "/dashboard/{guild_id}/quests/{quest_id}/{deed}" => post(writes::act_on_quest), name = "server_quest_action",
    }
}
