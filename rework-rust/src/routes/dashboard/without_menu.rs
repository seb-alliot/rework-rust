//! The pages without the dashboard's menu.
use super::page;
use crate::pages::{
    dashboard, evidence_file, login, member_space, my_servers, my_wrapped, public_pages,
    public_profile, shop,
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/boutique/{guild_id}" => page(shop::shop_page), name = "shop",
        "/login" => page(login::login), name = "login_page",
        "/palette" => page(dashboard::layout::command_palette::without_server), name = "command_palette",
        "/me" => page(member_space::member_space), name = "member_space_page",
        "/servers" => page(my_servers::my_servers), name = "my_servers_page",
        "/sanction-evidence/{file_id}" => page(evidence_file::evidence_file), name = "sanction_evidence_page",
        "/profile/{user_id}" => page(public_profile::public_profile), name = "public_profile_page",
        "/form/{form_id}" => page(public_pages::form::public_form), name = "public_form_page",
        "/appeal/{guild_id}" => page(public_pages::appeal::public_appeal), name = "public_appeal_page",
        "/transcripts/{transcript_id}" => page(public_pages::transcript::transcript), name = "transcript_page",
        "/support/track/{token}" => page(public_pages::support::tracked_ticket), name = "support_ticket_page",
        "/support/{guild_id}" => page(public_pages::support::new_ticket), name = "support_page",
        "/verify/{guild_id}/{token}" => page(public_pages::verification::verification), name = "verification_page",
        "/verify" => page(public_pages::verification::verification_refused), name = "verification_refused_page",
        "/wrapped" => page(my_wrapped::my_wrapped), name = "my_wrapped_page",
        "/w/s/{guild_id}" => page(public_pages::wrapped::server_wrapped), name = "server_wrapped_page",
        "/w/{token}" => page(public_pages::wrapped::shared_wrapped), name = "shared_wrapped_page",
    }
}
