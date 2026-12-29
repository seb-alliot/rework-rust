//! The addresses this crate answers.
use runique::prelude::*;

use super::traefik::read;

pub fn routes() -> Routes {
    urlpatterns! {
        // Traefik asks for it with its own token: the rest of `/api/internal` is closed.
        "/api/internal/custom-domains/traefik" => get(read), name = "custom_domains",
    }
}
