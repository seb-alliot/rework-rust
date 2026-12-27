//! The addresses this crate answers, under `/dashboard/{guild_id}/analytics`.
use runique::prelude::*;

use crate::{
    category_sheet,
    channel_sheet::{self, auto_clean},
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/analytics/channels/{channel_id}" => page(channel_sheet::channel_sheet), name = "server_channel_sheet",
        "/dashboard/{guild_id}/analytics/channels/{channel_id}/{tab}" => page(channel_sheet::channel_sheet), name = "server_channel_sheet_tab",
        "/dashboard/{guild_id}/analytics/channels/{channel_id}/config/auto-clean" => post(auto_clean::save_pace), name = "server_channel_auto_clean",
        "/dashboard/{guild_id}/analytics/channels/{channel_id}/config/auto-clean/{change}" => post(auto_clean::change), name = "server_channel_auto_clean_change",
        "/dashboard/{guild_id}/analytics/categories/{category_id}" => page(category_sheet::category_sheet), name = "server_category_sheet",
        "/dashboard/{guild_id}/analytics/categories/{category_id}/{tab}" => page(category_sheet::category_sheet), name = "server_category_sheet_tab",
    }
}
