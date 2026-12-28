//! The addresses this crate answers, under `/dashboard/{guild_id}/studio`.
use runique::prelude::*;

use super::{
    drawn_images::{add_emojis, put_on_role},
    library::delete_emojis,
    studio,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/studio" => page(studio), name = "server_studio",
        "/dashboard/{guild_id}/studio/emojis/add" => post(add_emojis), name = "server_studio_emoji_addition",
        "/dashboard/{guild_id}/studio/emojis/delete" => post(delete_emojis), name = "server_studio_emoji_deletion",
        "/dashboard/{guild_id}/studio/role-icon" => post(put_on_role), name = "server_studio_role_icon",
    }
}
