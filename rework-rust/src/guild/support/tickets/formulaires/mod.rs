//! The tickets: `/dashboard/{guild_id}/tickets`, and what opens or follows one outside
//! of the dashboard.

mod handling;
mod setup;

pub use handling::{
    asker_reply::AskerReply,
    channel_name::ChannelName,
    deletion_lock::DeletionLock,
    inbox_forms::{StaffAnswer, TicketAssignee, TicketRejection, TicketTags, TicketTransfer},
    priority::{KnownPriority, Priority},
    ticket_closing::TicketClosing,
    transcript_forms::{
        TranscriptCopy, TranscriptDetails, TranscriptPeriod, TranscriptPlace, TranscriptShare,
    },
    web_ticket::WebTicket,
};
pub use setup::{
    article_details::ArticleDetails,
    blacklisted_member::BlacklistedMember,
    connections::{TicketRepository, TicketStorage},
    foreign_tickets::{ForeignTicketSearch, ForeignTickets},
    macro_details::MacroDetails,
    signature::Signature,
    support_hours::{HOURS, MOST_SLOTS_A_DAY, Slot, hours_sent, slots_in, support_hours},
    ticket_lists::{
        KINDS, MOST_PROFILES, MOST_QUESTIONS, PROFILES, QUESTIONS, TicketKind, TicketProfile,
        places_in,
    },
    ticket_settings::TicketSettings,
};
