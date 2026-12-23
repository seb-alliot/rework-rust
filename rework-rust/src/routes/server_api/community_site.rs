//! `/api/site-admin/{guild_id}`: the website of a server, for its staff and
//! its writers.
//!
//! The bot keeps in memory which agent holds a site and what it serves of
//! it: it answers every write but a member's own card, and the routes that
//! aren't named here.
use crate::{
    bot::relay::forward_to_bot,
    guild::community_site::{comments, images, pages, staff_profile, state, visits},
};
use runique::prelude::*;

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
        "/api/site-admin/{guild_id}/staff-profile" => get(staff_profile::read).put(staff_profile::write), name = "site_staff_profile",
    }
}
