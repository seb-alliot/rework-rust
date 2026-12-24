//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/doing-lists`.
use runique::prelude::*;

use super::{
    card_thread, cards, change, create, read, read_assignees, read_for_source, read_one, remove,
    search, steps,
};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/doing-lists" => get(read).post(create), name = "doing_lists",
        "/api/dashboard/guilds/{guild_id}/doing-lists/assignees" => get(read_assignees), name = "doing_list_assignees",
        "/api/dashboard/guilds/{guild_id}/doing-lists/search" => get(search), name = "doing_list_search",
        "/api/dashboard/guilds/{guild_id}/doing-lists/for/{source}" => get(read_for_source), name = "doing_lists_for_source",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}" => get(read_one).patch(change).delete(remove), name = "doing_list",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/columns/order" => put(steps::reorder), name = "doing_list_steps_order",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/columns" => post(steps::add), name = "doing_list_steps",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/columns/{column_id}" => patch(steps::change).delete(steps::remove), name = "doing_list_step",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items" => post(cards::add), name = "doing_list_cards",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}" => patch(cards::change).delete(cards::remove), name = "doing_list_card",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}/events" => get(card_thread::read_thread), name = "doing_list_card_thread",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}/comments" => post(card_thread::add_comment), name = "doing_list_card_comments",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}/comments/{event_id}" => patch(card_thread::change_comment).delete(card_thread::remove_comment), name = "doing_list_card_comment",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}/links" => post(card_thread::add_link), name = "doing_list_card_links",
        "/api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}/links/{link_id}" => delete(card_thread::remove_link), name = "doing_list_card_link",
    }
}
