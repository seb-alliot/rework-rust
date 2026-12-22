//! What is read without signing in.
use crate::{bot::invite::invite, branding::branding, frontend::robots_txt, guild::news};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/branding" => get(branding), name = "branding",

        "/api/public/invite" => get(invite), name = "invite",
        "/api/public/guilds/{guild_id}/news" => get(news::read_public), name = "public_news",

        "/robots.txt" => get(robots_txt), name = "robots",
    }
}
