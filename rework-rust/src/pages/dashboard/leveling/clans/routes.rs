//! The addresses this crate answers, under `/dashboard/{guild_id}/clans`.
use runique::prelude::*;

use super::{
    act_on_all_clans, clans, clear_debt, forget_planning, give_points, launch_rebalance,
    preview_rebalance, remove_clan, resume, save, save_clan,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/clans" => page(clans).post(save), name = "server_clans",
        "/dashboard/{guild_id}/clans/{tab}" => page(clans).post(save), name = "server_clans_tab",
        "/dashboard/{guild_id}/clans/bets/debts/{user_id}/clear" => post(clear_debt), name = "server_clans_debt_clear",
        "/dashboard/{guild_id}/clans/deeds/{deed}" => post(act_on_all_clans), name = "server_clans_action",
        "/dashboard/{guild_id}/clans/list/{clan_id}" => post(save_clan), name = "server_clan_save",
        "/dashboard/{guild_id}/clans/list/{clan_id}/delete" => post(remove_clan), name = "server_clans_delete",
        "/dashboard/{guild_id}/clans/module/resume" => post(resume), name = "server_clans_resume",
        "/dashboard/{guild_id}/clans/points/{whom}/{way}" => post(give_points), name = "server_clans_give_points",
        "/dashboard/{guild_id}/clans/rebalance/launch" => post(launch_rebalance), name = "server_clans_rebalance",
        "/dashboard/{guild_id}/clans/rebalance/preview" => post(preview_rebalance), name = "server_clans_rebalance_preview",
        "/dashboard/{guild_id}/clans/seasons/forget" => post(forget_planning), name = "server_clans_planning_forget",
    }
}
