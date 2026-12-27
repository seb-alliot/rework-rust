//! The addresses this crate answers, under `/dashboard/{guild_id}/archipelago`.
use runique::prelude::*;

use super::{archipelago, chart, purse, writes};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/archipelago" => page(archipelago), name = "server_archipelago",
        "/dashboard/{guild_id}/archipelago/settings" => post(writes::save_settings), name = "server_archipelago_settings",
        "/dashboard/{guild_id}/archipelago/close" => post(writes::close_sea), name = "server_archipelago_close",
        "/dashboard/{guild_id}/archipelago/chart" => get(chart::whole_chart), name = "server_archipelago_chart",
        "/dashboard/{guild_id}/archipelago/life" => get(chart::life_alone), name = "server_archipelago_life",
        "/dashboard/{guild_id}/archipelago/purse" => get(purse::show_balance).post(purse::change_balance), name = "server_archipelago_purse",
    }
}
