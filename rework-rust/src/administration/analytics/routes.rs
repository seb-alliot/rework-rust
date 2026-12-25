//! The addresses this crate answers.
use runique::prelude::*;

use crate::{
    alerts, cohorts, csv_export, dashboard_usage, funnel, module_conversion, module_fleet, revenue,
    risks, segments, servers, setup_funnel,
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/admin/analytics/funnel" => get(funnel::read), name = "admin_acquisition_funnel",
        "/api/admin/analytics/funnel/onboarding" => get(setup_funnel::read), name = "admin_setup_funnel",
        "/api/admin/analytics/revenue" => get(revenue::read), name = "admin_revenue",
        "/api/admin/analytics/revenue/cohorts" => get(cohorts::read), name = "admin_revenue_cohorts",
        "/api/admin/analytics/segments" => get(segments::read), name = "admin_server_segments",
        "/api/admin/analytics/modules" => get(module_conversion::read), name = "admin_module_conversion",
        "/api/admin/analytics/guilds" => get(servers::read), name = "admin_server_explorer",
        "/api/admin/analytics/risks" => get(risks::read), name = "admin_servers_at_risk",
        "/api/admin/analytics/export.csv" => get(csv_export::read), name = "admin_analytics_csv",
        "/api/admin/analytics/alerts" => get(alerts::read).post(alerts::save), name = "admin_alert_thresholds",
        "/api/admin/analytics/dashboard-usage" => get(dashboard_usage::read), name = "admin_dashboard_usage",
        "/api/admin/analytics/module-fleet" => get(module_fleet::read), name = "admin_module_fleet",
    }
}
