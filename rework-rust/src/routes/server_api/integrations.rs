//! `/api/dashboard/guilds/{guild_id}/workflows`, `…/outgoing-webhooks` and
//! `…/mcp-keys`.
use crate::{
    bot::relay::forward_to_bot,
    guild::{mcp_keys, outgoing_webhooks, scheduled_tasks, workflows},
};
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/workflows" => get(workflows::read).post(workflows::create), name = "workflows",
        "/api/dashboard/guilds/{guild_id}/workflows/executions" => get(workflows::executions::read), name = "workflow_executions",
        "/api/dashboard/guilds/{guild_id}/workflows/executions/{execution_id}" => get(workflows::executions::read_one), name = "workflow_execution",
        "/api/dashboard/guilds/{guild_id}/workflows/validate" => post(workflows::validate), name = "workflow_validation",
        // The engine runs the test: the bot answers it.
        "/api/dashboard/guilds/{guild_id}/workflows/test" => post(forward_to_bot), name = "workflow_test",
        "/api/dashboard/guilds/{guild_id}/workflows/{workflow_id}" => get(workflows::read_one).put(workflows::change).delete(workflows::remove), name = "workflow",
        "/api/dashboard/guilds/{guild_id}/workflows/{workflow_id}/toggle" => post(workflows::switch), name = "workflow_switch",
        "/api/dashboard/guilds/{guild_id}/outgoing-webhooks" => get(outgoing_webhooks::read).post(outgoing_webhooks::create), name = "outgoing_webhooks",
        "/api/dashboard/guilds/{guild_id}/outgoing-webhooks/{webhook_id}" => patch(outgoing_webhooks::change).delete(outgoing_webhooks::remove), name = "outgoing_webhook",
        "/api/dashboard/guilds/{guild_id}/outgoing-webhooks/{webhook_id}/secret" => get(outgoing_webhooks::read_secret), name = "outgoing_webhook_secret",
        "/api/dashboard/guilds/{guild_id}/outgoing-webhooks/{webhook_id}/rotate-secret" => post(outgoing_webhooks::rotate_secret), name = "outgoing_webhook_rotate_secret",
        "/api/dashboard/guilds/{guild_id}/outgoing-webhooks/{webhook_id}/test" => post(outgoing_webhooks::test), name = "outgoing_webhook_test",
        "/api/dashboard/guilds/{guild_id}/outgoing-webhooks/{webhook_id}/deliveries" => get(outgoing_webhooks::read_deliveries), name = "outgoing_webhook_deliveries",
        "/api/dashboard/guilds/{guild_id}/outgoing-webhooks/{webhook_id}/deliveries/{delivery_id}" => get(outgoing_webhooks::read_delivery), name = "outgoing_webhook_delivery",
        "/api/dashboard/guilds/{guild_id}/outgoing-webhooks/{webhook_id}/deliveries/{delivery_id}/redeliver" => post(outgoing_webhooks::send_again), name = "outgoing_webhook_redeliver",

        // The bot runs the MCP server: `/mcp-logs` stays its own.
        "/api/dashboard/guilds/{guild_id}/mcp-keys" => get(mcp_keys::read).post(mcp_keys::create), name = "mcp_keys",
        "/api/dashboard/guilds/{guild_id}/mcp-keys/{key_id}" => delete(mcp_keys::turn_off), name = "mcp_key",
        "/api/dashboard/guilds/{guild_id}/mcp-keys/{key_id}/direct-url" => get(mcp_keys::read_direct_link), name = "mcp_key_direct_link",
        // Writing an automatic answer is checked by the bot, which then reads them again.
        "/api/dashboard/guilds/{guild_id}/triggers" => get(workflows::auto_responses::read).post(forward_to_bot), name = "auto_responses",
        // The bot holds the timers: it keeps the writes.
        "/api/dashboard/guilds/{guild_id}/schedules" => get(scheduled_tasks::read).post(forward_to_bot), name = "scheduled_tasks",
    }
}
