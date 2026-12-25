use runique::prelude::*;

// Ticket ouvert depuis le site : le membre est prévenu en MP quand le staff
// répond (au plus un message par délai, voir `lastNotifiedAt`).
model! {
    SiteTicketLink,
    table: "site_ticket_links",
    columns: camelCase,
    pk: id => Pk,
    {
        ticket_id: text [required, unique],
        guild_id: text [required],
        user_id: text [required],

        last_notified_at: timestamp [nullable],
        created_at: timestamp [auto_now],
    },
    meta: {
        indexes: [
            (guild_id) as "site_ticket_links_guildId_idx",
        ],
    },
}
