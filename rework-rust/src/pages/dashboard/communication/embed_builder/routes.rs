//! The addresses this crate answers, under `/dashboard/{guild_id}/embed-builder`.
use runique::prelude::*;

use super::{embed_builder, send_message};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/embed-builder" => page(embed_builder), name = "server_embed_builder",
        "/dashboard/{guild_id}/embed-builder/send" => post(send_message), name = "server_embed_builder_send",
    }
}
