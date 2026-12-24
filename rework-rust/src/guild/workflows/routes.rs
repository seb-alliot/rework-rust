//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}`.
use runique::prelude::*;

use super::{auto_responses, change, create, executions, read, read_one, remove, switch, validate};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/workflows" => get(read).post(create), name = "workflows",
        "/api/dashboard/guilds/{guild_id}/workflows/executions" => get(executions::read), name = "workflow_executions",
        "/api/dashboard/guilds/{guild_id}/workflows/executions/{execution_id}" => get(executions::read_one), name = "workflow_execution",
        "/api/dashboard/guilds/{guild_id}/workflows/validate" => post(validate), name = "workflow_validation",
        // The engine runs the test: the bot answers it.
        "/api/dashboard/guilds/{guild_id}/workflows/test" => post(forward_to_bot), name = "workflow_test",
        "/api/dashboard/guilds/{guild_id}/workflows/{workflow_id}" => get(read_one).put(change).delete(remove), name = "workflow",
        "/api/dashboard/guilds/{guild_id}/workflows/{workflow_id}/toggle" => post(switch), name = "workflow_switch",
        // Writing an automatic answer is checked by the bot, which then reads them again.
        "/api/dashboard/guilds/{guild_id}/triggers" => get(auto_responses::read).post(forward_to_bot), name = "auto_responses",
    }
}
