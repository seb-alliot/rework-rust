//! The addresses this crate answers, under `/dashboard/{guild_id}/channel-names`.
use runique::prelude::*;

use super::{channel_names, rename_channels};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/channel-names" => page(channel_names), name = "server_channel_names",
        "/dashboard/{guild_id}/channel-names/rename" => post(rename_channels), name = "server_channel_names_change",
    }
}
