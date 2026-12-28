//! The addresses this crate answers.
use runique::prelude::*;

use crate::{alerts, analytics, analytics_view, dashboard_use::activity, income::billing};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/admin/activity" => page(activity::activity), name = "administration_activity_page",
        "/admin/analytics" => page(analytics), name = "administration_analytics_page",
        "/admin/analytics/{view}" => page(analytics_view), name = "administration_analytics_view_page",
        "/admin/analytics/alerts/save" => post(alerts::save), name = "administration_analytics_save_alerts",
        "/admin/billing" => page(billing::billing), name = "administration_billing_page",
        "/admin/billing/{guild_id}/plan" => post(billing::set_plan), name = "administration_billing_set_plan",
        "/admin/billing/{guild_id}/resync" => post(billing::resync), name = "administration_billing_resync",
        "/admin/billing/{guild_id}/trial" => post(billing::give_trial_back), name = "administration_billing_give_trial_back",
        "/admin/billing/{guild_id}/detach" => post(billing::detach), name = "administration_billing_detach",
        "/admin/billing/{guild_id}/move" => post(billing::move_subscription), name = "administration_billing_move",
    }
}
