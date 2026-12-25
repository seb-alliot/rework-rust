//! The addresses this crate answers, under `/dashboard/{guild_id}/lotteries`.
use runique::prelude::*;

use super::{lines, lotteries, writes};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/lotteries" => page(lotteries), name = "server_lotteries",
        "/dashboard/{guild_id}/lotteries/{list}/line" => page(lines::line), name = "server_lottery_new_line",
        "/dashboard/{guild_id}/lotteries/save/{lottery_id}" => post(writes::save), name = "server_lottery_save",
        "/dashboard/{guild_id}/lotteries/{lottery_id}/{deed}" => post(writes::act_on_lottery), name = "server_lottery_action",
        "/dashboard/{guild_id}/lotteries/{lottery_id}/requests/{request_id}/{deed}" => post(writes::act_on_request), name = "server_lottery_request_decision",
        "/dashboard/{guild_id}/lotteries/{lottery_id}/winners/{winner_id}/{deed}" => post(writes::act_on_winner), name = "server_lottery_winner",
    }
}
