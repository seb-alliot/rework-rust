//! The addresses this crate answers, under `/dashboard/{guild_id}/setup`.
use runique::prelude::*;

use super::{setup, writes};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/setup" => page(setup), name = "server_setup",
        "/dashboard/{guild_id}/setup/language" => post(writes::save_language), name = "server_setup_language",
        "/dashboard/{guild_id}/setup/apply" => post(writes::lay_out), name = "server_setup_apply",
    }
}
