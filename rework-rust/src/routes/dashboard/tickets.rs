//! The tickets and their settings: `pages/dashboard/staff/tickets/`.
use super::page;
use crate::pages::dashboard::staff::tickets;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/tickets" => page(tickets::tickets), name = "server_tickets",
        "/dashboard/{guild_id}/tickets/{tab}" => page(tickets::tickets), name = "server_tickets_tab",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/message" => post(tickets::answer_member), name = "server_tickets_answer_member",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/assign" => post(tickets::assign), name = "server_tickets_assign",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/close" => post(tickets::close), name = "server_tickets_close",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/reject" => post(tickets::reject), name = "server_tickets_reject",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/priority" => post(tickets::change_priority), name = "server_tickets_change_priority",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/tags" => post(tickets::change_tags), name = "server_tickets_change_tags",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/lock" => post(tickets::lock), name = "server_tickets_lock",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/unlock" => post(tickets::unlock), name = "server_tickets_unlock",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/unarchive" => post(tickets::unarchive), name = "server_tickets_unarchive",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/rename" => post(tickets::rename), name = "server_tickets_rename",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/pins/{list_id}" => post(tickets::pin), name = "server_tickets_pin",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/pins/{list_id}/{pin_id}/remove" => post(tickets::unpin), name = "server_tickets_unpin",
        "/dashboard/{guild_id}/tickets/inbox/{ticket_id}/{deed}" => post(tickets::act), name = "server_tickets_act",
        "/dashboard/{guild_id}/tickets/macros/signature/save" => post(tickets::save_signature), name = "server_tickets_save_signature",
        "/dashboard/{guild_id}/tickets/macros/{macro_id}" => post(tickets::save_macro), name = "server_tickets_save_macro",
        "/dashboard/{guild_id}/tickets/macros/{macro_id}/switch/{state}" => post(tickets::switch_macro), name = "server_tickets_switch_macro",
        "/dashboard/{guild_id}/tickets/macros/{macro_id}/copy" => post(tickets::copy_macro), name = "server_tickets_copy_macro",
        "/dashboard/{guild_id}/tickets/macros/{macro_id}/delete" => post(tickets::remove_macro), name = "server_tickets_remove_macro",
        "/dashboard/{guild_id}/tickets/blacklist/new" => post(tickets::add_ban), name = "server_tickets_add_ban",
        "/dashboard/{guild_id}/tickets/blacklist/{user_id}/lift" => post(tickets::lift_ban), name = "server_tickets_lift_ban",
        "/dashboard/{guild_id}/tickets/transcripts/{transcript_id}/delete" => post(tickets::remove_transcript), name = "server_tickets_remove_transcript",
        "/dashboard/{guild_id}/tickets/config/save" => post(tickets::save_config), name = "server_tickets_save_config",
        "/dashboard/{guild_id}/tickets/config/panel" => post(tickets::send_panel), name = "server_tickets_send_panel",
        "/dashboard/{guild_id}/tickets/config/setup" => post(tickets::set_up), name = "server_tickets_set_up",
        "/dashboard/{guild_id}/tickets/config/types/{at}/copy" => post(tickets::copy_kind), name = "server_tickets_copy_kind",
        "/dashboard/{guild_id}/tickets/config/types/line" => page(tickets::new_kind), name = "server_tickets_new_kind",
        "/dashboard/{guild_id}/tickets/config/types/{at}/questions/line" => page(tickets::new_question), name = "server_tickets_new_question",
        "/dashboard/{guild_id}/tickets/config/profiles/line" => page(tickets::new_profile), name = "server_tickets_new_profile",
    }
}
