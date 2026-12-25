//! The addresses this crate answers, under `/dashboard/{guild_id}/tournaments`.
use runique::prelude::*;

use super::{
    add, add_entrant, add_player, admit, change, change_entrant, copy, enter_result, lay_out,
    order_entrants, paste_entrants, remove_player, reset_layout, save, schedule, settle_entrant,
    start, studio_format, tournaments, undo,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/tournaments" => page(tournaments), name = "server_tournaments",
        "/dashboard/{guild_id}/tournaments/studio" => page(studio_format), name = "server_tournaments_studio",
        "/dashboard/{guild_id}/tournaments/add" => post(add), name = "server_tournaments_add",
        "/dashboard/{guild_id}/tournaments/{tournament_id}/copy" => post(copy), name = "server_tournaments_copy",
        "/dashboard/{guild_id}/tournaments/{tournament_id}/save" => post(save), name = "server_tournament_save",
        "/dashboard/{guild_id}/tournaments/{tournament_id}/start" => post(start), name = "server_tournaments_start",
        "/dashboard/{guild_id}/tournaments/{tournament_id}/{deed}" => post(change), name = "server_tournament_action",
        "/dashboard/{guild_id}/tournaments/{tournament_id}/entrants/add" => post(add_entrant), name = "server_tournaments_add_entrant",
        "/dashboard/{guild_id}/tournaments/{tournament_id}/entrants/order" => post(order_entrants), name = "server_tournaments_order_entrants",
        "/dashboard/{guild_id}/tournaments/{tournament_id}/entrants/paste" => post(paste_entrants), name = "server_tournaments_paste_entrants",
        "/dashboard/{guild_id}/tournaments/{tournament_id}/entrants/waiting/{user_id}" => post(admit), name = "server_tournaments_admit",
        "/dashboard/{guild_id}/tournaments/{tournament_id}/entrants/{entrant_id}/change" => post(change_entrant), name = "server_tournaments_change_entrant",
        "/dashboard/{guild_id}/tournaments/{tournament_id}/entrants/{entrant_id}/{deed}" => post(settle_entrant), name = "server_tournaments_settle_entrant",
        "/dashboard/{guild_id}/tournaments/{tournament_id}/entrants/{entrant_id}/players/add" => post(add_player), name = "server_tournaments_add_player",
        "/dashboard/{guild_id}/tournaments/{tournament_id}/entrants/{entrant_id}/players/{user_id}/remove" => post(remove_player), name = "server_tournaments_remove_player",
        "/dashboard/{guild_id}/tournaments/{tournament_id}/history/{change_id}/undo" => post(undo), name = "server_tournaments_undo",
        "/dashboard/{guild_id}/tournaments/{tournament_id}/layout/{phase}" => post(lay_out), name = "server_tournaments_lay_out",
        "/dashboard/{guild_id}/tournaments/{tournament_id}/layout/{phase}/reset" => post(reset_layout), name = "server_tournaments_reset_layout",
        "/dashboard/{guild_id}/tournaments/{tournament_id}/results/{phase}/{stage}/{round}/{position}/{deed}" => post(enter_result), name = "server_tournaments_enter_result",
        "/dashboard/{guild_id}/tournaments/{tournament_id}/schedule/{phase}/{stage}/{round}/{position}" => post(schedule), name = "server_tournaments_schedule",
    }
}
