//! The addresses this crate answers, under `/dashboard/{guild_id}/security`.
use runique::prelude::*;

use super::{fix_all, fix_finding, overview, role_hierarchy::role_hierarchy};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/security" => page(overview), name = "server_security",
        "/dashboard/{guild_id}/security/hierarchy" => page(role_hierarchy), name = "server_security_hierarchy",
        "/dashboard/{guild_id}/security/fixes/one" => post(fix_finding), name = "server_security_fix",
        "/dashboard/{guild_id}/security/fixes/all" => post(fix_all), name = "server_security_fixes",
    }
}
