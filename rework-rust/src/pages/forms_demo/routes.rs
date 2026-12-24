//! The addresses this crate answers.
use runique::prelude::*;

use super::forms_page;
use pages_core::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dev/formulaires" => page(forms_page), name = "forms_demo",
    }
}
