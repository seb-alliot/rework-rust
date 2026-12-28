//! The addresses this crate answers.
use runique::prelude::*;

use crate::{
    banned_words, community_sites, gdpr_export, linked_accounts, message_search, security,
    user_search,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/admin/security" => page(security::security), name = "administration_security_page",
        "/admin/security/admins" => post(security::add_admin), name = "administration_security_add_admin",
        "/admin/security/admins/{user_id}/remove" => post(security::remove_admin), name = "administration_security_remove_admin",
        "/admin/security/bans" => post(security::ban), name = "administration_security_ban",
        "/admin/security/bans/{user_id}/remove" => post(security::unban), name = "administration_security_unban",
        "/admin/content" => page(banned_words::banned_words), name = "administration_content_page",
        "/admin/content/words" => post(banned_words::import), name = "administration_content_import",
        "/admin/content/words/{word_id}" => post(banned_words::edit), name = "administration_content_edit",
        "/admin/content/words/{word_id}/remove" => post(banned_words::remove), name = "administration_content_remove",
        "/admin/content/cleanup" => post(banned_words::clean_up), name = "administration_content_clean_up",
        "/admin/gdpr" => page(gdpr_export::gdpr_export), name = "administration_gdpr_page",
        "/admin/linked-accounts" => page(linked_accounts::linked_accounts), name = "administration_linked_accounts_page",
        "/admin/messages" => page(message_search::message_search), name = "administration_messages_page",
        "/admin/sites" => page(community_sites::community_sites), name = "administration_sites_page",
        "/admin/sites/reports/{report_id}" => post(community_sites::decide_report), name = "administration_sites_decide_report",
        "/admin/sites/templates/{template_id}" => post(community_sites::hide_template), name = "administration_sites_hide_template",
        "/admin/sites/{site_id}/suspend" => post(community_sites::suspend), name = "administration_sites_suspend",
        "/admin/sites/{site_id}/unsuspend" => post(community_sites::unsuspend), name = "administration_sites_unsuspend",
        "/admin/users" => page(user_search::user_search), name = "administration_users_page",
    }
}
