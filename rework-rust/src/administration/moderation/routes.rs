//! The addresses this crate answers.
use runique::prelude::*;

use crate::{accounts, banned_words, community_sites};
use base_bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/admin/sites" => get(community_sites::read_sites), name = "listed_community_sites",
        "/api/admin/sites/reports" => get(community_sites::read_reports), name = "reported_sites",
        "/api/admin/sites/reports/{report_id}" => patch(community_sites::decide_report), name = "reported_site",
        "/api/admin/sites/{site_id}/suspend" => post(community_sites::suspend), name = "admin_site_suspend",
        "/api/admin/sites/{site_id}/unsuspend" => post(community_sites::unsuspend), name = "admin_site_unsuspend",
        "/api/admin/sites/templates" => get(community_sites::read_reported_templates), name = "reported_site_templates",
        "/api/admin/sites/templates/{template_id}/hidden" => post(community_sites::hide_template), name = "site_template_hidden",
        "/api/admin/banned-words" => get(banned_words::read).post(banned_words::save), name = "global_banned_words",
        "/api/admin/banned-words/cleanup" => post(banned_words::clean_up), name = "global_banned_words_cleanup",
        "/api/admin/banned-words/{word_id}" => patch(banned_words::edit).delete(banned_words::remove), name = "global_banned_word",
        "/api/admin/admins" => get(accounts::read_admins).post(accounts::add_admin), name = "bot_admins",
        "/api/admin/admins/{user_id}" => delete(accounts::remove_admin), name = "bot_admin",
        // The bot keeps the blacklist in memory.
        "/api/admin/blacklist" => get(accounts::read_blacklist).post(forward_to_bot), name = "global_blacklist",
    }
}
