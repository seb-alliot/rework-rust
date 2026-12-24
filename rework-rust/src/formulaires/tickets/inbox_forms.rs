//! What the staff does with a ticket opened in the inbox:
//! `POST /dashboard/{guild_id}/tickets/inbox/{ticket_id}/…`.
use crate::formulaires::shared::page_form::{
    Sent::{Json, Number, Words, WordsIfAny, WordsOrNull},
    page_form,
};

page_form!(
    /// An answer to the member, which the bot sends: under the name of the staff, or
    /// under one of the profiles of the server.
    StaffAnswer,
    "ticket_answer",
    &[("content", Words), ("profileId", WordsIfAny)],
);

page_form!(
    /// Who is in charge of the ticket, nobody when it is empty: the bot tells Discord.
    TicketAssignee,
    "ticket_assignee",
    &[("userId", WordsOrNull)],
);

page_form!(
    /// How urgent it is: `guild::tickets::priority_and_tags`.
    TicketPriority,
    "ticket_priority",
    &[("priority", Words)],
);

page_form!(
    /// Its tags, all of them, and the one a button takes out: the same route.
    TicketTags,
    "ticket_tags",
    &[("tags", Json), ("removed", WordsIfAny)],
);

page_form!(
    /// Nobody deletes it for a while: `guild::tickets::deletion_lock`. Without a
    /// duration, for good.
    TicketLock,
    "ticket_lock",
    &[("durationMs", Number), ("reason", WordsOrNull)],
);

page_form!(
    /// Why a ticket waiting for an approval is refused, which the bot tells the member.
    TicketRejection,
    "ticket_rejection",
    &[("reason", WordsOrNull)],
);
