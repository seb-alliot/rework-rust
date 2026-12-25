//! The addresses this crate answers, under `/dashboard/{guild_id}/security/filters`.
use runique::prelude::*;

use super::{automod_filters, save_filters};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/security/filters" => page(automod_filters).post(save_filters), name = "server_automod_filters",
        "/dashboard/{guild_id}/security/filters/{tab}" => page(automod_filters).post(save_filters), name = "server_automod_filters_tab",
    }
}
