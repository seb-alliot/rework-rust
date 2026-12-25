//! The addresses this crate answers.
use runique::prelude::*;

use super::shop_page;
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/boutique/{guild_id}" => page(shop_page), name = "shop",
    }
}
