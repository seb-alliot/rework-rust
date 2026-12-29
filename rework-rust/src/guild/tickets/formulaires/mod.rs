//! The tickets: `/dashboard/{guild_id}/tickets`, and what opens or follows one outside
//! of the dashboard.

mod handling;
mod setup;

pub use handling::asker_reply::AskerReply;
pub use handling::channel_name::ChannelName;
pub use handling::deletion_lock::DeletionLock;
pub use handling::inbox_forms::{
    StaffAnswer, TicketAssignee, TicketRejection, TicketTags, TicketTransfer,
};
pub use handling::priority::{KnownPriority, Priority};
pub use handling::ticket_closing::TicketClosing;
pub use handling::web_ticket::WebTicket;
pub use setup::article_details::ArticleDetails;
pub use setup::blacklisted_member::BlacklistedMember;
pub use setup::connections::{TicketRepository, TicketStorage};
pub use setup::foreign_tickets::{ForeignTicketSearch, ForeignTickets};
pub use setup::macro_details::MacroDetails;
pub use setup::signature::Signature;
pub use setup::support_hours::{
    HOURS, MOST_SLOTS_A_DAY, Slot, hours_sent, slots_in, support_hours,
};
pub use setup::ticket_lists::{
    KINDS, MOST_PROFILES, MOST_QUESTIONS, PROFILES, QUESTIONS, TicketKind, TicketProfile, places_in,
};
pub use setup::ticket_settings::TicketSettings;
