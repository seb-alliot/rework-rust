//! The addresses this crate answers, under `/dashboard/{guild_id}/studio`.
use runique::prelude::*;

use super::{library::delete_emojis, studio};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/studio" => page(studio), name = "server_studio",
        "/dashboard/{guild_id}/studio/emojis/delete" => post(delete_emojis), name = "server_studio_emoji_deletion",
    }
}
