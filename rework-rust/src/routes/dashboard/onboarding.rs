//! The setup of a server, without the dashboard's menu. Nothing leads to this address:
//! it loses its `/preview` once every step is written, and `old_dashboard_addresses.rs`
//! its `/onboarding`.
use super::page;
use crate::pages::dashboard;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/onboarding/preview" => page(dashboard::onboarding::onboarding), name = "server_onboarding_page",
        "/dashboard/{guild_id}/onboarding/preview/defer" => post(dashboard::onboarding::defer), name = "server_onboarding_defer",
        "/dashboard/{guild_id}/onboarding/preview/language" => post(dashboard::onboarding::save_language), name = "server_onboarding_language",
        "/dashboard/{guild_id}/onboarding/preview/migration" => post(dashboard::onboarding::take_over), name = "server_onboarding_migration",
        "/dashboard/{guild_id}/onboarding/preview/timezone" => post(dashboard::onboarding::save_timezone), name = "server_onboarding_timezone",
    }
}
