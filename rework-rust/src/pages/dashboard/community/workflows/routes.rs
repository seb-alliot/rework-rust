//! The addresses this crate answers.
use runique::prelude::*;

use super::{change_workflow, save_workflow, workflows};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/triggers" => page(workflows), name = "server_triggers",
        "/dashboard/{guild_id}/triggers/save" => post(save_workflow), name = "server_trigger_save",
        "/dashboard/{guild_id}/triggers/{workflow_id}/{deed}" => post(change_workflow), name = "server_trigger_action",
        "/dashboard/{guild_id}/workflows" => page(workflows), name = "server_workflows",
    }
}
