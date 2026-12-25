//! The addresses this crate answers, under `/dashboard/{guild_id}/webhooks`.
use runique::prelude::*;

use super::{create, remove, reveal, rotate, save, send_again, switch, test, webhooks};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/webhooks" => page(webhooks).post(create), name = "server_webhooks",
        "/dashboard/{guild_id}/webhooks/{webhook_id}" => page(webhooks).post(save), name = "server_webhook",
        "/dashboard/{guild_id}/webhooks/{webhook_id}/deliveries/{delivery_id}/redeliver" => post(send_again), name = "server_webhook_redeliver",
        "/dashboard/{guild_id}/webhooks/{webhook_id}/remove" => post(remove), name = "server_webhook_remove",
        "/dashboard/{guild_id}/webhooks/{webhook_id}/secret" => post(reveal), name = "server_webhook_secret",
        "/dashboard/{guild_id}/webhooks/{webhook_id}/secret/rotate" => post(rotate), name = "server_webhook_secret_rotate",
        "/dashboard/{guild_id}/webhooks/{webhook_id}/switch" => post(switch), name = "server_webhook_switch",
        "/dashboard/{guild_id}/webhooks/{webhook_id}/test" => post(test), name = "server_webhook_test",
    }
}
