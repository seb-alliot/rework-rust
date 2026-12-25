//! The addresses this crate answers, under `/dashboard/{guild_id}/birthdays`.
use runique::prelude::*;

use super::{birthdays, create_role, new_message, post_panel, save, try_announcement};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/birthdays" => page(birthdays), name = "server_birthdays",
        "/dashboard/{guild_id}/birthdays/{tab}" => page(birthdays).post(save), name = "server_birthdays_tab",
        "/dashboard/{guild_id}/birthdays/announcement/messages/new" => page(new_message), name = "server_birthdays_new_message",
        "/dashboard/{guild_id}/birthdays/announcement/test" => post(try_announcement), name = "server_birthdays_test",
        "/dashboard/{guild_id}/birthdays/members/panel" => post(post_panel), name = "server_birthdays_panel",
        "/dashboard/{guild_id}/birthdays/rewards/role" => post(create_role), name = "server_birthdays_role",
    }
}
