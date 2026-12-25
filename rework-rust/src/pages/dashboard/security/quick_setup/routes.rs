//! The addresses this crate answers.
use runique::prelude::*;

use super::{quick_setup, save_level};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/security/quick-setup" => page(quick_setup).post(save_level), name = "server_security_quick_setup",
    }
}
