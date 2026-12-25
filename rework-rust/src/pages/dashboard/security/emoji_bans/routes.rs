//! The addresses this crate answers, under `/dashboard/{guild_id}/security/filters/emojis`.
use runique::prelude::*;

use super::{add_rule, emoji_bans, remove_rule};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/security/filters/emojis" => page(emoji_bans).post(add_rule), name = "server_emoji_bans",
        "/dashboard/{guild_id}/security/filters/emojis/{rule_id}/remove" => post(remove_rule), name = "server_emoji_ban_removal",
    }
}
