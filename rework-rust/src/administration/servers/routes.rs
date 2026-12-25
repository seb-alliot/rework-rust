//! The addresses this crate answers.
use runique::prelude::*;

use crate::{
    access, activation_codes, billing, gift, self_hosted, setup, staff_servers, whitelabel, wrapped,
};

pub fn routes() -> Routes {
    urlpatterns! {
        // Making a Wrapped and announcing it stay with the bot.
        "/api/admin/wrapped/status" => get(wrapped::read_status), name = "admin_wrapped_status",
        "/api/admin/wrapped/snapshot" => get(wrapped::read_snapshot), name = "admin_wrapped_snapshot",
        "/api/admin/wrapped/lock/{guild_id}" => put(wrapped::lock), name = "admin_wrapped_lock",
        "/api/admin/wrapped/guilds/{guild_id}" => delete(wrapped::purge), name = "admin_wrapped_of_server",
        "/api/admin/wrapped-announce/status" => get(wrapped::announcement::read_status), name = "admin_wrapped_announcements",
        "/api/admin/wrapped-announce/guilds/{guild_id}" => delete(wrapped::announcement::forget), name = "admin_wrapped_announcement",
        "/api/admin/gdpr/{user_id}/wrapped" => delete(wrapped::erasure::erase_member), name = "member_wrapped_erasure",
        "/api/admin/activation-codes" => get(activation_codes::read).post(activation_codes::add), name = "activation_codes",
        // What asks Discord or Stripe about a server stays with the bot.
        "/api/admin/guilds/{guild_id}/plan" => put(billing::set_plan), name = "admin_server_plan",
        "/api/admin/guilds/{guild_id}/billing/detach" => post(billing::detach), name = "admin_server_billing_detach",
        "/api/admin/guilds/{guild_id}/billing/trial-reset" => post(billing::reset_trial), name = "admin_server_trial_reset",
        "/api/admin/guilds/{guild_id}/billing/gift" => post(gift::give), name = "admin_server_gift",
        "/api/admin/guilds/{guild_id}/access/extend" => post(access::extend), name = "admin_server_access",
        "/api/admin/guilds/{guild_id}/skip-onboarding" => post(setup::skip), name = "admin_server_setup_skip",
        "/api/admin/guilds/{guild_id}/reset-server-template" => post(setup::reopen_template), name = "admin_server_template_reset",
        "/api/admin/staff-servers/reconcile" => post(staff_servers::reconcile), name = "staff_servers_reconcile",
        "/api/admin/whitelabel" => get(whitelabel::read).post(whitelabel::add), name = "whitelabel_instances",
        "/api/admin/whitelabel/{instance_id}" => get(whitelabel::read_one).patch(whitelabel::edit).delete(whitelabel::remove), name = "whitelabel_instance",
        "/api/admin/instances" => get(self_hosted::read), name = "self_hosted_instances",
        "/api/admin/instances/{client_id}/ban" => post(self_hosted::ban), name = "self_hosted_ban",
        "/api/admin/instances/{client_id}/unban" => post(self_hosted::unban), name = "self_hosted_unban",
        "/api/admin/instances/{client_id}/authorize" => post(self_hosted::authorize), name = "self_hosted_authorize",
        "/api/admin/instances/{client_id}/revoke" => post(self_hosted::revoke), name = "self_hosted_revoke",
    }
}
