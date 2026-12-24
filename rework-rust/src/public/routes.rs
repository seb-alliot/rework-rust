use super::branding::branding;
use crate::telemetry;
use base::bot::invite::invite;
use frontend::robots_txt;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/branding" => get(branding), name = "branding",

        "/api/public/invite" => get(invite), name = "invite",

        "/robots.txt" => get(robots_txt), name = "robots",
        // The same file.
        "/api/site/robots.txt" => get(robots_txt), name = "site_robots",

        "/api/dashboard/telemetry" => post(telemetry::record), name = "telemetry",
    }
}
