//! The addresses this crate answers.
use runique::prelude::*;

use super::state;
use crate::{
    audience::{own_sites, visits},
    content::{free_images, images, old_addresses, page_writing, pages, templates},
    discussion::{
        comments,
        forum::{board, order, removal, solution, staff_view, writing},
        page_comments, reports, votes,
    },
    support::{relayed_messages, ticket_opening},
    team::staff_profile,
};
use base_bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/site-admin/{guild_id}" => get(state::read).post(forward_to_bot).patch(forward_to_bot).delete(forward_to_bot), name = "site_state",
        // `POST …/pages/reorder` has the same shape: it goes to the bot too.
        "/api/site-admin/{guild_id}/pages/{page_id}" => get(pages::read).post(forward_to_bot).patch(page_writing::save).delete(page_writing::delete), name = "site_page",
        "/api/site-admin/{guild_id}/pages/{page_id}/revisions" => get(pages::read_revisions), name = "site_page_revisions",
        "/api/site-admin/{guild_id}/pages/{page_id}/revisions/{revision_id}" => get(pages::read_revision), name = "site_page_revision",
        "/api/site-admin/{guild_id}/pages/{page_id}/revisions/{revision_id}/restore" => post(page_writing::restore), name = "site_page_restored",
        "/api/site-admin/{guild_id}/pages/{page_id}/unpublish" => post(page_writing::unpublish), name = "site_page_unpublished",
        "/api/site-admin/{guild_id}/pages/{page_id}/schedule" => post(page_writing::schedule), name = "site_page_planned",
        "/api/site-admin/{guild_id}/pages/{page_id}/preview" => post(page_writing::preview), name = "site_page_preview",
        "/api/site-admin/{guild_id}/assets" => get(images::read).post(images::writing::send), name = "site_images",
        "/api/site-admin/{guild_id}/assets/{image_id}" => delete(images::writing::remove), name = "site_image_removal",
        "/api/site-admin/{guild_id}/comments" => get(comments::read), name = "site_comments",
        "/api/site-admin/{guild_id}/comments/{comment_id}" => delete(comments::remove).patch(forward_to_bot), name = "site_comment",
        "/api/site-admin/{guild_id}/analytics" => get(visits::read), name = "site_visits",
        "/api/site-admin/{guild_id}/staff-profile" => get(staff_profile::read).put(staff_profile::save_profile), name = "site_staff_profile",
        "/api/site-admin/{guild_id}/stock" => get(free_images::search), name = "site_free_images",
        "/api/site-admin/{guild_id}/votes" => get(votes::read).post(votes::writing::add), name = "site_votes",
        "/api/site-admin/{guild_id}/votes/reorder" => post(votes::writing::reorder), name = "site_votes_order",
        "/api/site-admin/{guild_id}/votes/{vote_site_id}" => patch(votes::writing::change).delete(votes::writing::remove), name = "site_vote",
        "/api/site-admin/{guild_id}/votes/{vote_site_id}/secret" => post(votes::writing::renew_secret), name = "site_vote_secret",
        "/api/site-admin/{guild_id}/templates" => get(templates::read).post(forward_to_bot), name = "site_templates",
        "/api/site-admin/{guild_id}/templates/undo" => post(templates::writing::undo), name = "site_template_undone",
        "/api/site-admin/{guild_id}/templates/keep" => post(templates::writing::keep), name = "site_template_kept",
        "/api/site-admin/{guild_id}/templates/{template_id}" => delete(templates::writing::remove), name = "site_template_removal",
        "/api/site-admin/{guild_id}/templates/{template_id}/report" => post(templates::writing::report), name = "site_template_report",
        "/api/site-admin/{guild_id}/forum" => get(staff_view::read), name = "site_staff_forum",
        "/api/site-admin/{guild_id}/forum/categories/reorder" => post(order::reorder), name = "site_forum_order",
        "/api/site-editor/mine" => get(own_sites::read), name = "sites_written",
        "/api/site/redirect" => get(old_addresses::read), name = "site_redirect",
        "/api/site/{site_id}/report" => post(reports::add), name = "site_report",
        "/api/site/{site_id}/pages/{page_id}/comments" => get(page_comments::read).post(page_comments::add), name = "site_page_comments",
        "/api/site/{site_id}/forum/fragment/{kind}/{id}" => get(board::read), name = "site_forum_fragment",
        "/api/site/{site_id}/forum/categories/{category_id}/topics" => post(writing::open_topic), name = "site_forum_new_topic",
        "/api/site/{site_id}/forum/topics/{topic_id}/posts" => post(writing::answer), name = "site_forum_answer",
        "/api/site/{site_id}/forum/topics/{topic_id}/accept" => post(solution::accept), name = "site_forum_solution",
        "/api/site/{site_id}/forum/posts/{post_id}" => delete(removal::remove), name = "site_forum_post_removal",
        "/api/site/{site_id}/tickets" => post(ticket_opening::open), name = "site_ticket_opening",
        "/api/site/{site_id}/tickets/{ticket_id}/messages" => post(relayed_messages::answer_ticket), name = "site_ticket_answer",
        "/api/site/{site_id}/applications/{application_id}/messages" => post(relayed_messages::answer_application), name = "site_application_answer",
    }
}
