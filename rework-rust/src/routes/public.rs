//! What is read without signing in.
use crate::{bot::invite::invite, branding::branding, frontend::robots_txt};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/branding" => get(branding), name = "branding",

        "/api/public/invite" => get(invite), name = "invite",

        "/robots.txt" => get(robots_txt), name = "robots",
    }
}
