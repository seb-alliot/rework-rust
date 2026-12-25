//! The addresses this crate answers.
use runique::prelude::*;

use super::member_sheet;
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/members/{user_id}" => page(member_sheet), name = "server_member_sheet",
    }
}
