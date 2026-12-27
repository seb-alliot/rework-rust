//! The address this crate answers.
use runique::prelude::*;

use super::stickers;
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/stickers" => page(stickers), name = "server_stickers",
    }
}
