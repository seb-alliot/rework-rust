//! The addresses this crate answers, under `/dashboard/{guild_id}/tickets`.
use runique::prelude::*;

use super::{
    act_on_ticket, add_ban, answer_member, assign, change_priority, change_tags, close, connection,
    copy_article, copy_kind, copy_macro, lift_ban, lock, new_kind, new_profile, new_question, pin,
    reject, remove_article, remove_connection, remove_macro, remove_transcript, rename,
    save_article, save_config, save_connection, save_macro, save_signature, search_foreign_tickets,
    send_panel, set_up, switch_article, switch_macro, take_foreign_tickets, test_connection,
    tickets, transfer, unarchive, unlock, unpin,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/tickets" => page(tickets), name = "server_tickets",
        "/dashboard/{guild_id}/tickets/{tab}" => page(tickets), name = "server_tickets_tab",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/message" => post(answer_member), name = "server_tickets_answer_member",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/assign" => post(assign), name = "server_tickets_assign",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/close" => post(close), name = "server_tickets_close",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/reject" => post(reject), name = "server_tickets_reject",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/transfer" => post(transfer), name = "server_tickets_transfer",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/priority" => post(change_priority), name = "server_tickets_change_priority",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/tags" => post(change_tags), name = "server_tickets_change_tags",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/lock" => post(lock), name = "server_tickets_lock",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/unlock" => post(unlock), name = "server_tickets_unlock",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/unarchive" => post(unarchive), name = "server_tickets_unarchive",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/rename" => post(rename), name = "server_tickets_rename",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/pins/{list_id}" => post(pin), name = "server_tickets_pin",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/pins/{list_id}/{pin_id}/remove" => post(unpin), name = "server_tickets_unpin",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/{deed}" => post(act_on_ticket), name = "server_ticket_action",
        "/dashboard/{guild_id}/tickets/articles/{article_id}" => post(save_article), name = "server_tickets_save_article",
        "/dashboard/{guild_id}/tickets/articles/{article_id}/switch/{state}" => post(switch_article), name = "server_tickets_switch_article",
        "/dashboard/{guild_id}/tickets/articles/{article_id}/copy" => post(copy_article), name = "server_tickets_copy_article",
        "/dashboard/{guild_id}/tickets/articles/{article_id}/delete" => post(remove_article), name = "server_tickets_remove_article",
        "/dashboard/{guild_id}/tickets/macros/signature/save" => post(save_signature), name = "server_tickets_save_signature",
        "/dashboard/{guild_id}/tickets/macros/{macro_id}" => post(save_macro), name = "server_tickets_save_macro",
        "/dashboard/{guild_id}/tickets/macros/{macro_id}/switch/{state}" => post(switch_macro), name = "server_tickets_switch_macro",
        "/dashboard/{guild_id}/tickets/macros/{macro_id}/copy" => post(copy_macro), name = "server_tickets_copy_macro",
        "/dashboard/{guild_id}/tickets/macros/{macro_id}/delete" => post(remove_macro), name = "server_tickets_remove_macro",
        "/dashboard/{guild_id}/tickets/blacklist/new" => post(add_ban), name = "server_tickets_add_ban",
        "/dashboard/{guild_id}/tickets/blacklist/{user_id}/lift" => post(lift_ban), name = "server_tickets_lift_ban",
        "/dashboard/{guild_id}/tickets/transcripts/{transcript_id}/delete" => post(remove_transcript), name = "server_tickets_remove_transcript",
        "/dashboard/{guild_id}/tickets/config/save" => post(save_config), name = "server_tickets_save_config",
        "/dashboard/{guild_id}/tickets/config/panel" => post(send_panel), name = "server_tickets_send_panel",
        "/dashboard/{guild_id}/tickets/config/setup" => post(set_up), name = "server_tickets_first_setup",
        "/dashboard/{guild_id}/tickets/config/import/scan" => post(search_foreign_tickets), name = "server_tickets_search_foreign",
        "/dashboard/{guild_id}/tickets/config/import/apply" => post(take_foreign_tickets), name = "server_tickets_take_foreign",
        "/dashboard/{guild_id}/tickets/config/connections/{connection}" => page(connection), name = "server_tickets_connection",
        "/dashboard/{guild_id}/tickets/config/connections/{connection}/save" => post(save_connection), name = "server_tickets_save_connection",
        "/dashboard/{guild_id}/tickets/config/connections/{connection}/delete" => post(remove_connection), name = "server_tickets_remove_connection",
        "/dashboard/{guild_id}/tickets/config/connections/{connection}/test" => post(test_connection), name = "server_tickets_test_connection",
        "/dashboard/{guild_id}/tickets/config/types/{at}/copy" => post(copy_kind), name = "server_tickets_copy_kind",
        "/dashboard/{guild_id}/tickets/config/types/line" => page(new_kind), name = "server_tickets_new_kind",
        "/dashboard/{guild_id}/tickets/config/types/{at}/questions/line" => page(new_question), name = "server_tickets_new_question",
        "/dashboard/{guild_id}/tickets/config/profiles/line" => page(new_profile), name = "server_tickets_new_profile",
    }
}
