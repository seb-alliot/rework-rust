use runique::prelude::*;

// Convocation d'un membre par la moderation : message a accuser (✅), fil
// d'echange avec propositions de creneau, et action a l'echeance si le membre
// n'a jamais repondu.
model! {
    Convocation,
    table: "convocations",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        staff_id: text [required],
        reason: text [required],
        deadline: timestamp [required],
        // ALERT (prevenir le staff) | WARN | TIMEOUT (24 h) | NONE
        expiry_action: text [default: "ALERT"],
        // Salon vocal ou le membre attend qu'on le prenne, une fois un creneau accepte.
        waiting_channel_id: text [nullable],

        channel_id: text [required],
        message_id: text [nullable],
        thread_id: text [nullable, unique],

        // PENDING (aucun signe du membre) | ANSWERED (accuse, message ou creneau) | EXPIRED | CLOSED
        status: text [default: "PENDING"],
        acknowledged_at: timestamp [nullable],
        answered_at: timestamp [nullable],
        closed_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "convocations_guildId_fkey",
    },
    meta: {
        indexes: [
            (status, deadline) as "convocations_status_deadline_idx",
            (guild_id, user_id) as "convocations_guildId_userId_idx",
            (message_id) as "convocations_messageId_idx",
        ],
    },
}
