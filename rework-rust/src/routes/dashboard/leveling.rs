//! The levels, the clans, the prestige, the seasons and the drops.
use super::page;
use crate::pages::dashboard;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/leveling" => page(dashboard::leveling::member_levels::member_levels).post(dashboard::leveling::member_levels::save), name = "server_leveling",
        "/dashboard/{guild_id}/leveling/{tab}" => page(dashboard::leveling::member_levels::member_levels).post(dashboard::leveling::member_levels::save), name = "server_leveling_tab",
        "/dashboard/{guild_id}/leveling/annonces/channel" => post(dashboard::leveling::member_levels::create_channel), name = "server_leveling_channel",
        "/dashboard/{guild_id}/leveling/gains/multipliers" => page(dashboard::leveling::member_levels::draw_multipliers), name = "server_leveling_multipliers",
        "/dashboard/{guild_id}/leveling/module/resume" => post(dashboard::leveling::member_levels::resume), name = "server_leveling_resume",
        "/dashboard/{guild_id}/leveling/presets/channel" => post(dashboard::leveling::member_levels::create_channel_at_start), name = "server_leveling_presets_channel",
        "/dashboard/{guild_id}/leveling/progression/resync-progress" => page(dashboard::leveling::member_levels::read_resync), name = "server_leveling_resync_progress",
        "/dashboard/{guild_id}/leveling/progression/resync/{deed}" => post(dashboard::leveling::member_levels::change_resync), name = "server_leveling_resync",
        "/dashboard/{guild_id}/leveling/progression/rewards" => post(dashboard::leveling::member_levels::add_reward), name = "server_leveling_rewards",
        "/dashboard/{guild_id}/leveling/progression/rewards/{reward_id}/delete" => post(dashboard::leveling::member_levels::remove_reward), name = "server_leveling_reward_delete",
        "/dashboard/{guild_id}/clans" => page(dashboard::leveling::clans::clans).post(dashboard::leveling::clans::save), name = "server_clans",
        "/dashboard/{guild_id}/clans/{tab}" => page(dashboard::leveling::clans::clans).post(dashboard::leveling::clans::save), name = "server_clans_tab",
        "/dashboard/{guild_id}/clans/bets/debts/{user_id}/clear" => post(dashboard::leveling::clans::clear_debt), name = "server_clans_debt_clear",
        "/dashboard/{guild_id}/clans/deeds/{deed}" => post(dashboard::leveling::clans::run_deed), name = "server_clans_deed",
        "/dashboard/{guild_id}/clans/list/{clan_id}" => post(dashboard::leveling::clans::save_clan), name = "server_clans_save",
        "/dashboard/{guild_id}/clans/list/{clan_id}/delete" => post(dashboard::leveling::clans::remove_clan), name = "server_clans_delete",
        "/dashboard/{guild_id}/clans/module/resume" => post(dashboard::leveling::clans::resume), name = "server_clans_resume",
        "/dashboard/{guild_id}/clans/points/{whom}/{way}" => post(dashboard::leveling::clans::give_points), name = "server_clans_give_points",
        "/dashboard/{guild_id}/clans/rebalance/launch" => post(dashboard::leveling::clans::launch_rebalance), name = "server_clans_rebalance",
        "/dashboard/{guild_id}/clans/rebalance/preview" => post(dashboard::leveling::clans::preview_rebalance), name = "server_clans_rebalance_preview",
        "/dashboard/{guild_id}/clans/seasons/forget" => post(dashboard::leveling::clans::forget_planning), name = "server_clans_planning_forget",
        "/dashboard/{guild_id}/prestige" => page(dashboard::leveling::prestige::prestige).post(dashboard::leveling::prestige::save), name = "server_prestige",
        "/dashboard/{guild_id}/prestige/{tab}" => page(dashboard::leveling::prestige::prestige).post(dashboard::leveling::prestige::save), name = "server_prestige_tab",
        "/dashboard/{guild_id}/prestige/annonces/channel" => post(dashboard::leveling::prestige::create_channel), name = "server_prestige_announce_channel",
        "/dashboard/{guild_id}/prestige/annonces/place" => post(dashboard::leveling::prestige::save_place), name = "server_prestige_announce_place",
        "/dashboard/{guild_id}/prestige/classement/{user_id}/adjust" => post(dashboard::leveling::prestige::adjust_points), name = "server_prestige_adjust",
        "/dashboard/{guild_id}/prestige/echelle/decay-preview" => page(dashboard::leveling::prestige::preview_decay), name = "server_prestige_decay",
        "/dashboard/{guild_id}/prestige/echelle/roles/{tier_key}" => post(dashboard::leveling::prestige::link_role), name = "server_prestige_tier_role",
        "/dashboard/{guild_id}/prestige/echelle/switches" => post(dashboard::leveling::prestige::save_switches), name = "server_prestige_role_switches",
        "/dashboard/{guild_id}/prestige/echelle/sync-progress" => page(dashboard::leveling::prestige::read_sync), name = "server_prestige_role_sync",
        "/dashboard/{guild_id}/prestige/echelle/{deed}" => post(dashboard::leveling::prestige::change_roles), name = "server_prestige_roles",
        "/dashboard/{guild_id}/prestige/evenements/{event_id}/cancel" => post(dashboard::leveling::prestige::cancel_event), name = "server_prestige_event_cancel",
        "/dashboard/{guild_id}/seasons" => page(dashboard::leveling::seasons::seasons).post(dashboard::leveling::seasons::save_season), name = "server_seasons",
        "/dashboard/{guild_id}/seasons/lines/{list}" => page(dashboard::leveling::seasons::new_line), name = "server_seasons_new_line",
        "/dashboard/{guild_id}/seasons/{season_id}/{change}" => post(dashboard::leveling::seasons::change_season), name = "server_seasons_change",
        "/dashboard/{guild_id}/drops" => page(dashboard::leveling::drops::drops).post(dashboard::leveling::drops::save), name = "server_drops",
        "/dashboard/{guild_id}/drops/items/{item_id}" => page(dashboard::leveling::drops::new_item), name = "server_drops_new_item",
        "/dashboard/{guild_id}/drops/module/resume" => post(dashboard::leveling::drops::resume), name = "server_drops_resume",
    }
}
