//! The address this crate answers.
use runique::prelude::*;

use super::banners;
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/banners" => page(banners), name = "server_banners",
    }
}
