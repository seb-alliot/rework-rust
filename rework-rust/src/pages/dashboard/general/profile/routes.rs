//! The addresses this crate answers, under `/dashboard/{guild_id}/profile`.
use runique::prelude::*;

use super::{profile, writes};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/profile" => page(profile), name = "server_profile",
        "/dashboard/{guild_id}/profile/{first}" => page(profile), name = "server_profile_tab_or_member",
        "/dashboard/{guild_id}/profile/{first}/{second}" => page(profile), name = "server_profile_member_tab",
        "/dashboard/{guild_id}/profile/rank_card/save" => post(writes::save_rank_card), name = "server_profile_save_rank_card",
        "/dashboard/{guild_id}/profile/notes/{member_id}/add" => post(writes::add_note), name = "server_profile_add_note",
        "/dashboard/{guild_id}/profile/notes/{member_id}/{note_id}/delete" => post(writes::delete_note), name = "server_profile_delete_note",
        "/dashboard/{guild_id}/profile/resignation/send" => post(writes::resign), name = "server_profile_resign",
        "/dashboard/{guild_id}/profile/api_keys/create" => post(writes::create_key), name = "server_profile_create_key",
        "/dashboard/{guild_id}/profile/api_keys/{key_id}/revoke" => post(writes::revoke_key), name = "server_profile_revoke_key",
    }
}
