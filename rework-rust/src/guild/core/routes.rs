//! The addresses this crate answers.
use runique::prelude::*;

use super::{language, mcp, modules, network, notifications, timezone, user, wrapped};
use base_bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/admin/feedback" => get(user::feedback::read_all), name = "all_feedback",
        "/api/user/me" => get(user::views::read_own_account), name = "me",
        "/api/user/guilds" => get(user::views::guilds), name = "my_guilds",
        "/api/user/member-guilds" => get(user::joined_guilds::read), name = "my_joined_guilds",
        "/api/user/servers" => get(user::views::servers), name = "my_servers",
        "/api/user/wrapped/status" => get(user::wrapped::global_status), name = "wrapped_global_status",
        "/api/user/wrapped/guilds/{guild_id}/status" => get(user::wrapped::guild_status), name = "wrapped_status",
        "/api/user/me/birthdays" => get(user::birthdays::read), name = "my_birthdays",
        "/api/user/me/birthdays/{guild_id}" => put(user::birthdays::save).delete(user::birthdays::remove), name = "my_birthday",
        "/api/user/me/tickets" => get(user::tickets::read), name = "my_tickets",
        "/api/user/me/tickets/{ticket_id}" => get(user::tickets::read_one), name = "my_ticket",
        "/api/user/me/tickets/{ticket_id}/reply" => post(user::tickets::reply), name = "my_ticket_reply",
        // Reporting and answering write to someone on Discord: the bot keeps them.
        "/api/feedback/mine" => get(user::feedback::read_mine), name = "my_feedback",
        "/api/feedback/{id}" => get(user::feedback::read_one), name = "feedback_report",
        "/api/feedback/{id}/attachments/{attachment_id}" => get(user::feedback::download_attachment), name = "feedback_attachment",
        // `rank-card/preview`, a drawing, is the bot's.
        "/api/user/rank-card" => get(user::rank_card::read).put(user::rank_card::save_rank_card), name = "rank_card",
        // A new language writes the panels left on Discord again: the bot's.
        "/api/dashboard/guilds/{guild_id}/language" => get(language::read).patch(forward_to_bot), name = "language",
        "/api/dashboard/guilds/{guild_id}/timezone" => get(timezone::read).patch(timezone::save_timezone), name = "timezone",
        "/api/dashboard/guilds/{guild_id}/billing/network/guilds/{target_guild_id}" => delete(network::leaving::remove), name = "server_network_member",
        "/api/dashboard/guilds/{guild_id}/billing/network" => post(network::founding::save).get(network::reading::read), name = "billing_network",
        // `modules/stats`, only read, has the shape of a module's address.
        "/api/dashboard/guilds/{guild_id}/modules/{module_id}" => put(modules::switch::switch_module).get(modules::read_usage), name = "module",
        "/api/dashboard/guilds/{guild_id}/notifications/features" => get(notifications::feature_settings::read), name = "feature_settings",
        // The bot answers the rest of `/.well-known` (`left_to_bot`).
        "/.well-known/oauth-authorization-server" => get(mcp::discovery::authorization_server), name = "mcp_authorization_server",
        "/.well-known/openid-configuration" => get(mcp::discovery::authorization_server), name = "mcp_openid_configuration",
        "/.well-known/oauth-protected-resource" => get(mcp::discovery::protected_resource), name = "mcp_protected_resource",
        "/.well-known/oauth-protected-resource/api/mcp/{guild_id}" => get(mcp::discovery::protected_resource_of_server), name = "mcp_protected_resource_of_server",
        "/.well-known/oauth-authorization-server/api/mcp/{guild_id}" => get(mcp::discovery::authorization_server_of_server), name = "mcp_authorization_server_of_server",
        "/.well-known/openid-configuration/api/mcp/{guild_id}" => get(mcp::discovery::authorization_server_of_server), name = "mcp_openid_configuration_of_server",
        // Its `activity-image`, a drawing, is the bot's.
        "/api/public/profile/{user_id}" => get(user::public_profile::read).patch(user::public_profile::save), name = "public_profile",
        "/api/public/wrapped/share/{token}" => get(user::wrapped_share::read_shared), name = "shared_wrapped",
        // The sign-in that handed Discord's token to the browser is closed.
        "/api/auth/discord/token-exchange" => post(user::former_sign_in::refuse), name = "former_sign_in",
        // Choosing the channel checks the bot may write there.
        "/api/user/wrapped/guilds/{guild_id}/announce" => get(wrapped::announcement::read).put(forward_to_bot), name = "wrapped_announcement",
        // Sharing computes a Wrapped never opened yet: the bot's.
        "/api/user/wrapped/guilds/{guild_id}/me/share" => delete(user::wrapped_share::revoke).post(forward_to_bot), name = "wrapped_share",
    }
}
