//! The addresses this crate answers.
use runique::prelude::*;

use super::{command_access, save_access};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/command-access" => page(command_access).post(save_access), name = "server_command_access",
    }
}
