//! The addresses this crate answers, under `/dashboard/{guild_id}/seasons`.
use runique::prelude::*;

use super::{change_season, new_line, save_season, seasons};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/seasons" => page(seasons).post(save_season), name = "server_seasons",
        "/dashboard/{guild_id}/seasons/lines/{list}" => page(new_line), name = "server_seasons_new_line",
        "/dashboard/{guild_id}/seasons/{season_id}/{change}" => post(change_season), name = "server_seasons_change",
    }
}
