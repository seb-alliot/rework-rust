//! The addresses this crate answers.
use runique::prelude::*;

use super::{role_permissions, role_summary};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/roles/{role_id}" => page(role_summary), name = "server_role_sheet",
        "/dashboard/{guild_id}/roles/{role_id}/permissions" => page(role_permissions), name = "server_role_sheet_permissions",
    }
}
