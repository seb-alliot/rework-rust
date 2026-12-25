//! The addresses this crate answers.
use runique::prelude::*;

use crate::{analytics, analytics_view, dashboard_use::activity, income::billing};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/admin/activity" => page(activity::activity), name = "administration_activity_page",
        "/admin/analytics" => page(analytics), name = "administration_analytics_page",
        "/admin/analytics/{view}" => page(analytics_view), name = "administration_analytics_view_page",
        "/admin/billing" => page(billing::billing), name = "administration_billing_page",
    }
}
