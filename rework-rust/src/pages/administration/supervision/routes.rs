//! The addresses this crate answers.
use runique::prelude::*;

use crate::{ai_supervision, audit, configuration, performance, shards, writes};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/admin/audit" => page(audit::audit), name = "administration_audit_page",
        "/admin/ai" => page(ai_supervision::ai_supervision), name = "administration_ai_page",
        "/admin/ai/training/start" => post(writes::start_training), name = "administration_ai_start_training",
        "/admin/config" => page(configuration::configuration), name = "administration_configuration_page",
        "/admin/config/maintenance" => post(writes::set_maintenance), name = "administration_configuration_set_maintenance",
        "/admin/config/bot-status" => post(writes::save_bot_status), name = "administration_configuration_save_bot_status",
        "/admin/config/errors/remove" => post(writes::purge_errors), name = "administration_configuration_purge_errors",
        "/admin/config/errors/{group}/remove" => post(writes::purge_group), name = "administration_configuration_purge_group",
        "/admin/performance" => page(performance::performance), name = "administration_performance_page",
        "/admin/shards" => page(shards::shards), name = "administration_shards_page",
        "/admin/shards/save" => post(writes::save_shards), name = "administration_shards_save",
        "/admin/shards/restart" => post(writes::restart_shards), name = "administration_shards_restart_all",
        "/admin/shards/{shard_id}/restart" => post(writes::restart_shard), name = "administration_shards_restart",
    }
}
