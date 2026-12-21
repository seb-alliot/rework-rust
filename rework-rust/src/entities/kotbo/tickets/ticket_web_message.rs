use runique::prelude::*;

model! {
    TicketWebMessage,
    table: "ticket_web_messages",
    columns: camelCase,
    pk: id => Pk,
    {
        ticket_id: Pk [required],
        author_id: text [nullable],
        author_name: text [required],
        author_email: text [nullable],
        is_staff: bool [default: false],
        // WEB | EMAIL | DASHBOARD
        source: text [default: "WEB"],
        content: text [required],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Ticket via ticket_id [cascade, cascade] as "ticket_web_messages_ticketId_fkey",
    },
    meta: {
        indexes: [
            (ticket_id, created_at) as "ticket_web_messages_ticketId_createdAt_idx",
        ],
    },
}
