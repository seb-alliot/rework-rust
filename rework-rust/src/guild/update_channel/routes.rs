//! The addresses this crate answers.
use runique::prelude::*;

use super::{read, save_channel};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/patch-notes" => get(read).put(save_channel), name = "update_channel",
    }
}
