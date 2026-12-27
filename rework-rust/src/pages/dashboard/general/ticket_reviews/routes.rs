//! The addresses this crate answers.
use runique::prelude::*;

use super::{
    removal::{ask_deletion, delete_review},
    ticket_reviews,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/ticket-reviews" => page(ticket_reviews), name = "server_ticket_reviews",
        "/dashboard/{guild_id}/ticket-reviews/{review_id}/delete" => post(delete_review), name = "server_ticket_reviews_delete",
        "/dashboard/{guild_id}/ticket-reviews/{review_id}/ask-deletion" => post(ask_deletion), name = "server_ticket_reviews_ask_deletion",
    }
}
