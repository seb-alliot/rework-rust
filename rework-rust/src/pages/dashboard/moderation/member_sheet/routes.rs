//! The addresses this crate answers.
use runique::prelude::*;

use super::{member_sheet, messages::member_messages};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/members/{user_id}" => page(member_sheet), name = "server_member_sheet",
        "/dashboard/{guild_id}/members/{user_id}/messages" => get(member_messages), name = "server_member_messages",
    }
}
