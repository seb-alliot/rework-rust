//! The addresses this crate answers.
use runique::prelude::*;

use crate::{
    activation, instances, server_list, server_sheet, support_server, whitelabel, wrapped,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/admin/activation" => page(activation::activation), name = "administration_activation_page",
        "/admin/instances" => page(instances::instances), name = "administration_instances_page",
        "/admin/servers" => page(server_list::servers), name = "administration_servers_page",
        "/admin/support-server" => page(support_server::support_server), name = "administration_support_server_page",
        "/admin/whitelabel" => page(whitelabel::whitelabel), name = "administration_whitelabel_page",
        "/admin/wrapped" => page(wrapped::wrapped), name = "administration_wrapped_page",
        "/admin/servers/{guild_id}" => page(server_sheet::server_sheet), name = "administration_server_page",
    }
}
