use runique::prelude::*;

// Convocation d'un membre par la moderation : message a accuser (✅), fil
// d'echange avec propositions de creneau, et action a l'echeance si le membre
// n'a jamais repondu.
model! {
    Convocation,
    table: "convocations",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        staff_id: text [required],
        reason: text [required],
        deadline: timestamp_tz [required],
        // ALERT (prevenir le staff) | WARN | TIMEOUT (24 h) | NONE
        expiry_action: text [default: "ALERT"],
        // Salon vocal ou le membre attend qu'on le prenne, une fois un creneau accepte.
        waiting_channel_id: text [nullable],

        channel_id: text [required],
        message_id: text [nullable],
        thread_id: text [nullable, unique],

        // PENDING (aucun signe du membre) | ANSWERED (accuse, message ou creneau) | EXPIRED | CLOSED
        status: text [default: "PENDING"],
        acknowledged_at: timestamp_tz [nullable],
        answered_at: timestamp_tz [nullable],
        closed_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (status, deadline),
            (guild_id, user_id),
            (message_id),
        ],
    },
}
