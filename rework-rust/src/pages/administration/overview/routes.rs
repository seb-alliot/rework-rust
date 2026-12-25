//! The addresses this crate answers.
use runique::prelude::*;

use crate::overview;
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/admin" => page(overview), name = "administration_page",
    }
}
