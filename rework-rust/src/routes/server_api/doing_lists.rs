//! `/api/dashboard/guilds/{guild_id}/doing-lists`: the boards of the staff,
//! their steps and their cards.
use crate::guild::doing_lists;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/doing-lists" => get(doing_lists::read).post(doing_lists::create), name = "doing_lists",
        "/api/dashboard/guilds/{guild_id}/doing-lists/assignees" => get(doing_lists::read_assignees), name = "doing_list_assignees",
        "/api/dashboard/guilds/{guild_id}/doing-lists/search" => get(doing_lists::search), name = "doing_list_search",
        "/api/dashboard/guilds/{guild_id}/doing-lists/for/{source}" => get(doing_lists::read_for_source), name = "doing_lists_for_source",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}" => get(doing_lists::read_one).patch(doing_lists::change).delete(doing_lists::remove), name = "doing_list",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/columns/order" => put(doing_lists::steps::reorder), name = "doing_list_steps_order",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/columns" => post(doing_lists::steps::add), name = "doing_list_steps",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/columns/{column_id}" => patch(doing_lists::steps::change).delete(doing_lists::steps::remove), name = "doing_list_step",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items" => post(doing_lists::cards::add), name = "doing_list_cards",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}" => patch(doing_lists::cards::change).delete(doing_lists::cards::remove), name = "doing_list_card",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}/events" => get(doing_lists::card_thread::read_thread), name = "doing_list_card_thread",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}/comments" => post(doing_lists::card_thread::add_comment), name = "doing_list_card_comments",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}/comments/{event_id}" => patch(doing_lists::card_thread::change_comment).delete(doing_lists::card_thread::remove_comment), name = "doing_list_card_comment",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}/links" => post(doing_lists::card_thread::add_link), name = "doing_list_card_links",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}/links/{link_id}" => delete(doing_lists::card_thread::remove_link), name = "doing_list_card_link",
    }
}
