//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/outgoing-webhooks`.
use runique::prelude::*;

use super::{
    change, create, read, read_deliveries, read_delivery, read_secret, remove, rotate_secret,
    send_again, test,
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/outgoing-webhooks" => get(read).post(create), name = "outgoing_webhooks",
        "/api/dashboard/guilds/{guild_id}/outgoing-webhooks/{webhook_id}" => patch(change).delete(remove), name = "outgoing_webhook",
        "/api/dashboard/guilds/{guild_id}/outgoing-webhooks/{webhook_id}/secret" => get(read_secret), name = "outgoing_webhook_secret",
        "/api/dashboard/guilds/{guild_id}/outgoing-webhooks/{webhook_id}/rotate-secret" => post(rotate_secret), name = "outgoing_webhook_rotate_secret",
        "/api/dashboard/guilds/{guild_id}/outgoing-webhooks/{webhook_id}/test" => post(test), name = "outgoing_webhook_test",
        "/api/dashboard/guilds/{guild_id}/outgoing-webhooks/{webhook_id}/deliveries" => get(read_deliveries), name = "outgoing_webhook_deliveries",
        "/api/dashboard/guilds/{guild_id}/outgoing-webhooks/{webhook_id}/deliveries/{delivery_id}" => get(read_delivery), name = "outgoing_webhook_delivery",
        "/api/dashboard/guilds/{guild_id}/outgoing-webhooks/{webhook_id}/deliveries/{delivery_id}/redeliver" => post(send_again), name = "outgoing_webhook_redeliver",
    }
}
