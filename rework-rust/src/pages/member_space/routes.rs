//! The addresses this crate answers.
use runique::prelude::*;

use super::member_space;
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/me" => page(member_space), name = "member_space_page",
    }
}
