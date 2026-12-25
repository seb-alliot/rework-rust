//! The addresses this crate answers, under `/dashboard/{guild_id}/public-pages`.
use runique::prelude::*;

use super::{public_pages, save_announcement, save_look};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/public-pages" => page(public_pages).post(save_look), name = "server_public_pages",
        "/dashboard/{guild_id}/public-pages/wrapped" => post(save_announcement), name = "server_wrapped_announcement_form",
    }
}
