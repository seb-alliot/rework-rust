//! The tickets: `/dashboard/{guild_id}/tickets`, and what opens or follows one outside
//! of the dashboard.
mod asker_reply;
mod blacklisted_member;
mod channel_name;
mod deletion_lock;
mod inbox_forms;
mod macro_details;
mod priority;
mod signature;
mod support_tools;
mod ticket_closing;
mod ticket_config;
mod ticket_settings;
mod web_address;
mod web_ticket;

pub use asker_reply::AskerReply;
pub use blacklisted_member::BlacklistedMember;
pub use channel_name::ChannelName;
pub use deletion_lock::DeletionLock;
pub use inbox_forms::{
    StaffAnswer, TicketAssignee, TicketLock, TicketPriority, TicketRejection, TicketTags,
};
pub use macro_details::MacroDetails;
pub use priority::Priority;
pub use signature::Signature;
pub use support_tools::{NewBan, OwnSignature, SavedMacro};
pub use ticket_closing::TicketClosing;
pub use ticket_config::{
    KINDS, MOST_PROFILES, MOST_QUESTIONS, PROFILES, QUESTIONS, TicketConfig, TicketKind, places_in,
};
pub use ticket_settings::TicketSettings;
pub use web_ticket::WebTicket;
