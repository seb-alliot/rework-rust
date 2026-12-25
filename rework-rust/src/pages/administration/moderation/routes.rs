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
        "/admin/content" => page(banned_words::banned_words), name = "administration_content_page",
        "/admin/gdpr" => page(gdpr_export::gdpr_export), name = "administration_gdpr_page",
        "/admin/linked-accounts" => page(linked_accounts::linked_accounts), name = "administration_linked_accounts_page",
        "/admin/messages" => page(message_search::message_search), name = "administration_messages_page",
        "/admin/sites" => page(community_sites::community_sites), name = "administration_sites_page",
        "/admin/users" => page(user_search::user_search), name = "administration_users_page",
    }
}
