//! The addresses this crate answers, under `/dashboard/{guild_id}/ai-features`.
use runique::prelude::*;

use super::{
    ai_features,
    writes::{add_key, change_key, choose},
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/ai-features" => page(ai_features), name = "server_ai_features",
        "/dashboard/{guild_id}/ai-features/modules" => post(choose), name = "server_ai_features_module",
        "/dashboard/{guild_id}/ai-features/keys/new" => post(add_key), name = "server_ai_features_new_key",
        "/dashboard/{guild_id}/ai-features/keys/{key_id}/{deed}" => post(change_key), name = "server_ai_features_key",
    }
}
