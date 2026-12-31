//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/quests`.
use runique::prelude::*;

use super::{change, read, remove, save_quest};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/quests" => get(read).post(save_quest), name = "quests",
        "/api/dashboard/guilds/{guild_id}/quests/{quest_id}" => patch(change).delete(remove), name = "quest",
    }
}
