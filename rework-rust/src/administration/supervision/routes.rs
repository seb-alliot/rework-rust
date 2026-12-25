//! The addresses this crate answers.
use runique::prelude::*;

use crate::{audit_log, bot_errors, maintenance};
use base_bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/admin/audit" => get(audit_log::read), name = "admin_audit_log",
        "/api/admin/audit/actions" => get(audit_log::read_actions), name = "admin_audit_log_actions",
        "/api/admin/errors" => get(bot_errors::read).delete(bot_errors::purge), name = "bot_errors",
        // The bot keeps in memory that it is closed for maintenance.
        "/api/admin/config" => get(maintenance::read).post(forward_to_bot), name = "bot_maintenance",
    }
}
