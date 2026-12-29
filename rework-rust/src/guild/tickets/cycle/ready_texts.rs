//! The texts the staff keeps ready, a macro or a signature, filled with what they say
//! of the ticket.
// Bot: ticketMacroService.ts, `renderMacroContent`.
use super::replaced;
use entities_support::ticket::Model;

/// Where the text is sent.
pub(crate) struct Place<'a> {
    pub guild_id: &'a str,
    pub channel_id: &'a str,
    pub server_name: &'a str,
}

/// `text` with its `{names}` replaced; `staff` is who writes it.
pub(crate) fn filled(text: &str, ticket: &Model, staff: &str, place: &Place<'_>) -> String {
    let user = format!("<@{}>", ticket.user_id);
    let (guild_id, channel_id) = (place.guild_id, place.channel_id);
    let channel = format!("<#{channel_id}>");
    let link = format!("https://discord.com/channels/{guild_id}/{channel_id}");
    let label = ticket.ticket_type_label.as_deref();
    let label = label.filter(|label| !label.is_empty()).unwrap_or("Ticket");
    let values = [
        ("user", user.as_str()),
        ("username", &ticket.username),
        ("staff", staff),
        ("ticket_id", &ticket.id),
        ("ticket_channel", &channel),
        ("ticket_link", &link),
        ("ticket_type", label),
        ("ticket_reason", &ticket.reason),
        ("server", place.server_name),
    ];
    replaced(text, &values)
}
