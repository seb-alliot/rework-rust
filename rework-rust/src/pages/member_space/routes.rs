//! The addresses this crate answers.
use runique::prelude::*;

use super::{birthdays, member_space, public_profile, rank_card, sites, tickets, tournaments};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/me" => page(member_space), name = "member_space_page",
        "/me/profile" => get(public_profile::show), name = "member_space_profile",
        "/me/profile/save" => post(public_profile::save), name = "member_space_profile_save",
        "/me/birthdays" => get(birthdays::show), name = "member_space_birthdays",
        "/me/birthdays/{guild_id}/save" => post(birthdays::save), name = "member_space_birthday_save",
        "/me/birthdays/{guild_id}/remove" => post(birthdays::remove), name = "member_space_birthday_remove",
        "/me/tournaments" => get(tournaments::show), name = "member_space_tournaments",
        "/me/tickets" => get(tickets::show), name = "member_space_tickets",
        "/me/tickets/{ticket_id}" => get(tickets::open), name = "member_space_ticket",
        "/me/tickets/{ticket_id}/reply" => post(tickets::reply), name = "member_space_ticket_reply",
        "/me/sites" => get(sites::show), name = "member_space_sites",
        "/me/sites/{guild_id}/{kind}/create" => post(sites::create), name = "member_space_site_page_create",
        "/me/rank_card/save" => post(rank_card::save), name = "member_space_rank_card_save",
    }
}
