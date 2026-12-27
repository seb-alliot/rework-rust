//! The addresses this crate answers, under `/dashboard/{guild_id}/security/accounts`.
use runique::prelude::*;

use super::{
    change_link, choose_main_account, decide_detection, deploy_identity, double_accounts,
    keep_messages, save_identity, save_settings, scan_members,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/security/accounts" => page(double_accounts), name = "server_double_accounts",
        "/dashboard/{guild_id}/security/accounts/scan" => post(scan_members), name = "server_double_accounts_scan",
        "/dashboard/{guild_id}/security/accounts/telemetry" => post(keep_messages), name = "server_double_accounts_telemetry",
        "/dashboard/{guild_id}/security/accounts/links/{link_id}/{change}" => post(change_link), name = "server_double_accounts_link",
        "/dashboard/{guild_id}/security/accounts/detections/{user_id}/{decision}" => post(decide_detection), name = "server_double_accounts_detection",
        "/dashboard/{guild_id}/security/accounts/groups" => post(choose_main_account), name = "server_double_accounts_group",
        "/dashboard/{guild_id}/security/accounts/{tab}" => page(double_accounts).post(save_settings), name = "server_double_accounts_tab",
        "/dashboard/{guild_id}/security/accounts/verification/save" => post(save_identity), name = "server_double_accounts_identity",
        "/dashboard/{guild_id}/security/accounts/verification/deploy" => post(deploy_identity), name = "server_double_accounts_identity_deploy",
    }
}
