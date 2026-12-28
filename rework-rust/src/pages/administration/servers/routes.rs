//! The addresses this crate answers.
use runique::prelude::*;

use crate::{
    activation, instances, server_list, server_sheet, support_server, whitelabel, wrapped,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/admin/activation" => page(activation::activation), name = "administration_activation_page",
        "/admin/activation/codes" => post(activation::add), name = "administration_activation_add",
        "/admin/activation/codes/{code_id}/remove" => post(activation::remove), name = "administration_activation_remove",
        "/admin/instances" => page(instances::instances), name = "administration_instances_page",
        "/admin/instances/{client_id}/ban" => post(instances::ban), name = "administration_instances_ban",
        "/admin/instances/{client_id}/unban" => post(instances::unban), name = "administration_instances_unban",
        "/admin/servers" => page(server_list::servers), name = "administration_servers_page",
        "/admin/servers/staff/reconcile" => post(server_list::reconcile), name = "administration_servers_reconcile",
        "/admin/servers/{guild_id}/invite" => post(server_list::invite), name = "administration_servers_invite",
        "/admin/servers/{guild_id}/rescan" => post(server_list::rescan), name = "administration_servers_rescan",
        "/admin/servers/{guild_id}/resync" => post(server_list::resync), name = "administration_servers_resync",
        "/admin/servers/{guild_id}/template" => post(server_list::reopen_template), name = "administration_servers_reopen_template",
        "/admin/servers/{guild_id}/setup" => post(server_list::skip_setup), name = "administration_servers_skip_setup",
        "/admin/servers/{guild_id}/leave" => post(server_list::leave), name = "administration_servers_leave",
        "/admin/support-server/save" => post(support_server::save), name = "administration_support_server_save",
        "/admin/support-server" => page(support_server::support_server), name = "administration_support_server_page",
        "/admin/whitelabel" => page(whitelabel::whitelabel), name = "administration_whitelabel_page",
        "/admin/whitelabel/brands" => post(whitelabel::add), name = "administration_whitelabel_add",
        "/admin/whitelabel/{instance_id}/start" => post(whitelabel::start), name = "administration_whitelabel_start",
        "/admin/whitelabel/{instance_id}/stop" => post(whitelabel::stop), name = "administration_whitelabel_stop",
        "/admin/whitelabel/{instance_id}/remove" => post(whitelabel::remove), name = "administration_whitelabel_remove",
        "/admin/whitelabel/{instance_id}/servers" => post(whitelabel::attach), name = "administration_whitelabel_attach",
        "/admin/whitelabel/{instance_id}/servers/{guild_id}/remove" => post(whitelabel::detach), name = "administration_whitelabel_detach",
        "/admin/wrapped" => page(wrapped::wrapped), name = "administration_wrapped_page",
        "/admin/wrapped/{guild_id}/lock" => post(wrapped::lock), name = "administration_wrapped_lock",
        "/admin/wrapped/{guild_id}/purge" => post(wrapped::purge), name = "administration_wrapped_purge",
        "/admin/wrapped/announce/{step}" => post(wrapped::announce), name = "administration_wrapped_announce",
        "/admin/servers/{guild_id}" => page(server_sheet::server_sheet), name = "administration_server_page",
    }
}
