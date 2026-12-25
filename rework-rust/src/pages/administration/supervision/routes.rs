//! The addresses this crate answers.
use runique::prelude::*;

use crate::{ai_supervision, audit, configuration, performance, shards};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/admin/audit" => page(audit::audit), name = "administration_audit_page",
        "/admin/ai" => page(ai_supervision::ai_supervision), name = "administration_ai_page",
        "/admin/config" => page(configuration::configuration), name = "administration_configuration_page",
        "/admin/performance" => page(performance::performance), name = "administration_performance_page",
        "/admin/shards" => page(shards::shards), name = "administration_shards_page",
    }
}
