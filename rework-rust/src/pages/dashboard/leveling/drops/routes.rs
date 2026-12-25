//! The addresses this crate answers, under `/dashboard/{guild_id}/drops`.
use runique::prelude::*;

use super::{drops, new_item, resume, save};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/drops" => page(drops).post(save), name = "server_drops",
        "/dashboard/{guild_id}/drops/items/{item_id}" => page(new_item), name = "server_drops_new_item",
        "/dashboard/{guild_id}/drops/module/resume" => post(resume), name = "server_drops_resume",
    }
}
