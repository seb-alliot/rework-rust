use runique::prelude::*;

model! {
    SuspendedInviter,
    table: "suspended_inviters",
    pk: id => Pk,
    {
        guild_id: text [required],
        // ID Discord du créateur
        user_id: text [required],
        // Tag de l'utilisateur
        user_tag: text [nullable],
        // Raison de la suspension
        reason: text [nullable],
        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, user_id)],
    },
}
