//! The addresses this crate answers.
use runique::prelude::*;

use super::ticket_reviews;
use pages_core::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/ticket-reviews" => page(ticket_reviews), name = "server_ticket_reviews",
    }
}
