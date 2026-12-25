//! The addresses this crate answers, under `/dashboard/{guild_id}/role-colors`.
use runique::prelude::*;

use super::{apply_color, role_colors};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/role-colors" => page(role_colors), name = "server_role_colors",
        "/dashboard/{guild_id}/role-colors/apply" => post(apply_color), name = "server_role_color_change",
    }
}
