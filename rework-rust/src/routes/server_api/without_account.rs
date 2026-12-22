//! What is read or sent without signing in: the discovery of a server's MCP
//! endpoint by OAuth clients, the images of Kotbo's announcements, the
//! steps a visitor of Kotbo's website takes, and reporting a community site.
use crate::{
    administration::broadcast_media,
    bot::relay::forward_to_bot,
    frontend::robots_txt,
    guild::{community_site::reports, mcp::discovery, onboarding::landing_funnel},
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        // The bot answers the rest of `/.well-known` (`left_to_bot`).
        "/.well-known/oauth-authorization-server" => get(discovery::authorization_server), name = "mcp_authorization_server",
        "/.well-known/openid-configuration" => get(discovery::authorization_server), name = "mcp_openid_configuration",
        "/.well-known/oauth-protected-resource" => get(discovery::protected_resource), name = "mcp_protected_resource",
        "/.well-known/oauth-protected-resource/api/mcp/{guild_id}" => get(discovery::protected_resource_of_server), name = "mcp_protected_resource_of_server",
        "/.well-known/oauth-authorization-server/api/mcp/{guild_id}" => get(discovery::authorization_server_of_server), name = "mcp_authorization_server_of_server",
        "/.well-known/openid-configuration/api/mcp/{guild_id}" => get(discovery::authorization_server_of_server), name = "mcp_openid_configuration_of_server",

        "/api/public/broadcast-media/{token}" => get(broadcast_media::read), name = "broadcast_media",
        // Another site asking first whether it may send is answered by the bot, as before.
        "/api/public/funnel" => post(landing_funnel::tell).options(forward_to_bot), name = "landing_funnel",
        "/api/site/{site_id}/report" => post(reports::add), name = "site_report",
        // The same file as `/robots.txt`.
        "/api/site/robots.txt" => get(robots_txt), name = "site_robots",
    }
}
