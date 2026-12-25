//! The addresses this crate answers.
use runique::prelude::*;

use crate::not_found;

pub fn routes() -> Routes {
    urlpatterns! {
        "/admin/modules" => get(not_found::former_modules), name = "administration_former_modules",
        "/admin/" => get(not_found::not_found), name = "administration_home_with_slash",
        "/admin/{*path}" => get(not_found::not_found), name = "administration_not_found",
    }
}
