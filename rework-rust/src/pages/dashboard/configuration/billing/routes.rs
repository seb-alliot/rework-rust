//! The addresses this crate answers, under `/dashboard/{guild_id}/billing`.
use runique::prelude::*;

use super::{alert::payment_alert, billing, buy_plan, open_owned_portal, open_portal, transfer};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/billing" => page(billing).post(buy_plan), name = "server_billing",
        "/dashboard/{guild_id}/billing/alert" => get(payment_alert), name = "server_billing_alert",
        "/dashboard/{guild_id}/billing/portal" => post(open_portal), name = "server_billing_portal",
        "/dashboard/{guild_id}/billing/owned/{server_id}/portal" => post(open_owned_portal), name = "server_billing_owned_portal",
        "/dashboard/{guild_id}/billing/transfer" => post(transfer), name = "server_billing_transfer",
    }
}
