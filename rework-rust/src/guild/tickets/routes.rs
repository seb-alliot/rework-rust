//! The addresses this crate answers.
use runique::prelude::*;

use super::outside_discord;
use crate::{
    handling::{
        agents, channel_name, deletion_lock, inbox, out_of_archives, priority_and_tags,
        ticket_sheet,
    },
    quality::{satisfaction, statistics},
    records::{signed_transcript, transcript_reading, transcripts},
    setup::{articles, blacklist, change_settings, macros, settings, signature},
};
use base_bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/tickets" => get(inbox::read), name = "tickets",
        "/api/dashboard/guilds/{guild_id}/tickets/agents" => get(agents::read), name = "ticket_agents",
        "/api/dashboard/guilds/{guild_id}/tickets/blacklist" => get(blacklist::read).post(blacklist::add), name = "ticket_blacklist",
        "/api/dashboard/guilds/{guild_id}/tickets/{ticket_id}" => get(ticket_sheet::read), name = "ticket",
        "/api/dashboard/guilds/{guild_id}/tickets/articles" => get(articles::read).post(articles::add), name = "ticket_articles",
        "/api/dashboard/guilds/{guild_id}/tickets/articles/{article_id}" => patch(articles::change).delete(articles::remove), name = "ticket_article",
        "/api/dashboard/guilds/{guild_id}/tickets/macros" => get(macros::read).post(macros::add), name = "ticket_macros",
        "/api/dashboard/guilds/{guild_id}/tickets/macros/{macro_id}" => patch(macros::change).delete(macros::remove), name = "ticket_macro",
        "/api/dashboard/guilds/{guild_id}/tickets/signature" => get(signature::read).put(signature::save_signature), name = "ticket_signature",
        // Sending the panel again (`tickets/config/send-embed`) stays with the bot.
        "/api/dashboard/guilds/{guild_id}/tickets/config" => get(settings::read).patch(change_settings::change), name = "ticket_settings",
        "/api/dashboard/guilds/{guild_id}/tickets/stats" => get(statistics::read), name = "ticket_statistics",
        "/api/dashboard/guilds/{guild_id}/tickets/transcripts" => get(transcript_reading::read), name = "ticket_transcripts",
        "/api/dashboard/guilds/{guild_id}/tickets/transcripts/{transcript_id}" => delete(transcripts::remove).get(transcript_reading::read_one), name = "ticket_transcript",
        // Archiving writes the transcript, which the bot still does.
        "/api/dashboard/guilds/{guild_id}/tickets/{ticket_id}/lock" => post(deletion_lock::lock), name = "ticket_lock",
        "/api/dashboard/guilds/{guild_id}/tickets/{ticket_id}/unlock" => post(deletion_lock::unlock), name = "ticket_unlock",
        "/api/dashboard/guilds/{guild_id}/tickets/{ticket_id}/rename" => post(channel_name::rename), name = "ticket_rename",
        "/api/dashboard/guilds/{guild_id}/tickets/{ticket_id}/properties" => patch(priority_and_tags::change), name = "ticket_properties",
        "/api/dashboard/guilds/{guild_id}/tickets/{ticket_id}/unarchive" => post(out_of_archives::unarchive), name = "ticket_unarchive",
        "/api/dashboard/guilds/{guild_id}/tickets/blacklist/{user_id}" => delete(blacklist::remove), name = "ticket_blacklist_entry",
        "/api/dashboard/guilds/{guild_id}/satisfaction" => get(satisfaction::read), name = "satisfaction",
        "/api/dashboard/guilds/{guild_id}/satisfaction/trend" => get(satisfaction::read_trend), name = "satisfaction_trend",
        "/api/dashboard/guilds/{guild_id}/satisfaction/reviews" => get(satisfaction::read_reviews), name = "satisfaction_reviews",
        "/api/dashboard/guilds/{guild_id}/satisfaction/staff/{staff_id}/reviews" => get(satisfaction::read_of_staff), name = "satisfaction_of_staff",
        "/api/public/transcripts/{transcript_id}" => get(signed_transcript::read), name = "signed_transcript",
        // The form's own page and following a ticket show the server's name: the bot's.
        "/api/public/tickets/{guild_id}" => post(outside_discord::open).get(forward_to_bot), name = "public_ticket",
        "/api/public/tickets/track/{token}/reply" => post(outside_discord::answer), name = "public_ticket_answer",
        "/api/public/tickets/{guild_id}/inbound-email" => post(outside_discord::receive_mail), name = "public_ticket_mail",
    }
}
