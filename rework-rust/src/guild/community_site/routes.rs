//! The addresses this crate answers.
use runique::prelude::*;

use super::{comments, images, old_addresses, pages, reports, staff_profile, state, visits};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/site-admin/{guild_id}" => get(state::read).post(forward_to_bot).patch(forward_to_bot).delete(forward_to_bot), name = "site_state",
        // `POST …/pages/reorder` has the same shape: it goes to the bot too.
        "/api/site-admin/{guild_id}/pages/{page_id}" => get(pages::read).post(forward_to_bot).patch(forward_to_bot).delete(forward_to_bot), name = "site_page",
        "/api/site-admin/{guild_id}/pages/{page_id}/revisions" => get(pages::read_revisions), name = "site_page_revisions",
        "/api/site-admin/{guild_id}/pages/{page_id}/revisions/{revision_id}" => get(pages::read_revision), name = "site_page_revision",
        "/api/site-admin/{guild_id}/assets" => get(images::read).post(forward_to_bot), name = "site_images",
        "/api/site-admin/{guild_id}/comments" => get(comments::read), name = "site_comments",
        "/api/site-admin/{guild_id}/analytics" => get(visits::read), name = "site_visits",
        "/api/site-admin/{guild_id}/staff-profile" => get(staff_profile::read).put(staff_profile::save_profile), name = "site_staff_profile",
        "/api/site/redirect" => get(old_addresses::read), name = "site_redirect",
        "/api/site/{site_id}/report" => post(reports::add), name = "site_report",
    }
}
