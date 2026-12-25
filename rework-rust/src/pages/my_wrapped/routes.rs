//! The addresses this crate answers.
use runique::prelude::*;

use super::my_wrapped;
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/wrapped" => page(my_wrapped), name = "my_wrapped_page",
    }
}
