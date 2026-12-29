//! The addresses this crate answers.
use runique::prelude::*;

use super::{alert, overview, portal, staff_access, status};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/billing" => get(status::read), name = "billing_status",
        "/api/dashboard/guilds/{guild_id}/billing/alert" => get(alert::read), name = "billing_alert",
        "/api/dashboard/guilds/{guild_id}/billing/portal" => post(portal::open), name = "billing_portal",
        "/api/dashboard/guilds/{guild_id}/billing/staff-access" => patch(staff_access::save), name = "billing_staff_access",
        "/api/dashboard/billing/overview" => get(overview::read), name = "billing_overview",
        "/api/dashboard/billing/owned/{guild_id}/portal" => post(portal::open_owned), name = "billing_owned_portal",
    }
}
