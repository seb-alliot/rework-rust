//! The addresses this crate answers, under `/dashboard/{guild_id}/doing-lists`.
use runique::prelude::*;

use super::{
    add_card, add_comment, add_link, add_step, change_card, change_comment, change_list,
    change_step, create_list, doing_lists, linkable, move_card, move_step, remove_card,
    remove_comment, remove_link, remove_list, remove_step,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/doing-lists" => page(doing_lists).post(create_list), name = "server_doing_lists",
        "/dashboard/{guild_id}/doing-lists/{list_id}" => page(doing_lists), name = "server_doing_list",
        "/dashboard/{guild_id}/doing-lists/{list_id}/details" => post(change_list), name = "server_doing_list_change",
        "/dashboard/{guild_id}/doing-lists/{list_id}/delete" => post(remove_list), name = "server_doing_list_delete",
        "/dashboard/{guild_id}/doing-lists/{list_id}/steps" => post(add_step), name = "server_doing_list_steps",
        "/dashboard/{guild_id}/doing-lists/{list_id}/steps/{column_id}" => post(change_step), name = "server_doing_list_step",
        "/dashboard/{guild_id}/doing-lists/{list_id}/steps/{column_id}/delete" => post(remove_step), name = "server_doing_list_step_delete",
        "/dashboard/{guild_id}/doing-lists/{list_id}/steps/{column_id}/to/{place}" => post(move_step), name = "server_doing_list_step_move",
        "/dashboard/{guild_id}/doing-lists/{list_id}/cards" => post(add_card), name = "server_doing_list_cards",
        "/dashboard/{guild_id}/doing-lists/{list_id}/cards/{item_id}" => post(change_card), name = "server_doing_list_card",
        "/dashboard/{guild_id}/doing-lists/{list_id}/cards/{item_id}/delete" => post(remove_card), name = "server_doing_list_card_delete",
        "/dashboard/{guild_id}/doing-lists/{list_id}/cards/{item_id}/to/{column_id}" => post(move_card), name = "server_doing_list_card_move",
        "/dashboard/{guild_id}/doing-lists/{list_id}/cards/{item_id}/linkable" => page(linkable), name = "server_doing_list_card_linkable",
        "/dashboard/{guild_id}/doing-lists/{list_id}/cards/{item_id}/links" => post(add_link), name = "server_doing_list_card_links",
        "/dashboard/{guild_id}/doing-lists/{list_id}/cards/{item_id}/links/{link_id}/delete" => post(remove_link), name = "server_doing_list_card_link_delete",
        "/dashboard/{guild_id}/doing-lists/{list_id}/cards/{item_id}/comments" => post(add_comment), name = "server_doing_list_card_comments",
        "/dashboard/{guild_id}/doing-lists/{list_id}/cards/{item_id}/comments/{event_id}" => post(change_comment), name = "server_doing_list_card_comment",
        "/dashboard/{guild_id}/doing-lists/{list_id}/cards/{item_id}/comments/{event_id}/delete" => post(remove_comment), name = "server_doing_list_card_comment_delete",
    }
}
