//! The addresses this crate answers, under `/dashboard/{guild_id}/security/filters/nicknames`.
use runique::prelude::*;

use super::{add_word, change_settings, change_word, nickname_moderation};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/security/filters/nicknames" => page(nickname_moderation).post(add_word), name = "server_nicknames",
        "/dashboard/{guild_id}/security/filters/nicknames/settings/{change}" => post(change_settings), name = "server_nicknames_settings",
        "/dashboard/{guild_id}/security/filters/nicknames/words/{word_id}/{change}" => post(change_word), name = "server_nicknames_word",
        "/dashboard/{guild_id}/security/filters/nicknames/{list}" => page(nickname_moderation), name = "server_nicknames_list",
    }
}
