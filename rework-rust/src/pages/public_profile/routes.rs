//! The addresses this crate answers.
use runique::prelude::*;

use super::public_profile;
use pages_core::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/profile/{user_id}" => page(public_profile), name = "public_profile_page",
    }
}
