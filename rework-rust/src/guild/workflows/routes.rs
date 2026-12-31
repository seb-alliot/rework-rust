//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}`.
use runique::prelude::*;

use super::{
    auto_response_writes, auto_responses, change, checking::trial, create, executions, read,
    read_one, remove, switch, validate,
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/workflows" => get(read).post(create), name = "workflows",
        "/api/dashboard/guilds/{guild_id}/workflows/executions" => get(executions::read), name = "workflow_executions",
        "/api/dashboard/guilds/{guild_id}/workflows/executions/{execution_id}" => get(executions::read_one), name = "workflow_execution",
        "/api/dashboard/guilds/{guild_id}/workflows/validate" => post(validate), name = "workflow_validation",
        "/api/dashboard/guilds/{guild_id}/workflows/test" => post(trial::test), name = "workflow_test",
        "/api/dashboard/guilds/{guild_id}/workflows/{workflow_id}" => get(read_one).put(change).delete(remove), name = "workflow",
        "/api/dashboard/guilds/{guild_id}/workflows/{workflow_id}/toggle" => post(switch), name = "workflow_switch",
        "/api/dashboard/guilds/{guild_id}/triggers" => get(auto_responses::read).post(auto_response_writes::create), name = "auto_responses",
        "/api/dashboard/guilds/{guild_id}/triggers/emojis" => get(auto_responses::read_emojis), name = "auto_response_emojis",
        "/api/dashboard/guilds/{guild_id}/triggers/{trigger_id}" => patch(auto_response_writes::change).delete(auto_response_writes::remove), name = "auto_response",
    }
}
