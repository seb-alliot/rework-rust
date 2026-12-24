//! The inbox of the tickets: `/dashboard/{guild_id}/tickets`.
mod asker_reply;
mod blacklisted_member;
mod channel_name;
mod deletion_lock;
mod macro_details;
mod priority;
mod signature;
mod ticket_closing;
mod ticket_settings;
mod web_address;
mod web_ticket;

pub use asker_reply::AskerReply;
pub use blacklisted_member::BlacklistedMember;
pub use channel_name::ChannelName;
pub use deletion_lock::DeletionLock;
pub use macro_details::MacroDetails;
pub use priority::Priority;
pub use signature::Signature;
pub use ticket_closing::TicketClosing;
pub use ticket_settings::TicketSettings;
pub use web_ticket::WebTicket;
