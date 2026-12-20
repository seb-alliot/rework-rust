use runique::prelude::*;

// Signature d'un membre du staff, collee sous ses macros et ses reponses de
// ticket. Accepte les memes variables que les macros ({staff}, {server}...).
model! {
    TicketStaffSignature,
    table: "ticket_staff_signatures",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        // Vide = pas de signature : la ligne peut n'exister que pour `sendAsMe`.
        content: text [default: ""],
        // Poste au nom du staff (pseudo, avatar) via un webhook du salon plutot
        // qu'au nom du bot. Retombe sur le bot quand le webhook est impossible.
        send_as_me: bool [default: true],

        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, user_id)],
    },
}
