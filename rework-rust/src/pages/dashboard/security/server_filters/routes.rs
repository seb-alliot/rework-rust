//! The addresses this crate answers, under `/dashboard/{guild_id}/security/filters/servers`.
use runique::prelude::*;

use super::{add_rule, add_server, remove_rule, save_filters, server_filters};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/security/filters/servers" => page(server_filters).post(save_filters), name = "server_filters",
        "/dashboard/{guild_id}/security/filters/servers/listed" => post(add_server), name = "server_filters_known_servers",
        "/dashboard/{guild_id}/security/filters/servers/file-rules" => post(add_rule), name = "server_filters_file_rules",
        "/dashboard/{guild_id}/security/filters/servers/file-rules/{rule_id}/remove" => post(remove_rule), name = "server_filters_file_rule_removal",
    }
}
