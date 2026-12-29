//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/ai`.
use runique::prelude::*;

use super::{assist, choices, keys, read};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/ai" => get(read), name = "ai_features",
        "/api/dashboard/guilds/{guild_id}/ai/assist" => get(assist::read).post(assist::write), name = "ai_assist",
        "/api/dashboard/guilds/{guild_id}/ai/modules" => put(choices::change), name = "ai_module_choice",
        "/api/dashboard/guilds/{guild_id}/ai/keys" => post(keys::add), name = "ai_keys",
        "/api/dashboard/guilds/{guild_id}/ai/keys/{key_id}" => put(keys::change_limits).delete(keys::remove), name = "ai_key",
        "/api/dashboard/guilds/{guild_id}/ai/keys/{key_id}/models" => get(keys::list_models), name = "ai_key_models",
        "/api/dashboard/guilds/{guild_id}/ai/keys/{key_id}/model" => put(keys::change_model), name = "ai_key_model",
    }
}
