use runique::prelude::*;

model! {
    SuspendedInviter,
    table: "suspended_inviters",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // ID Discord du créateur
        user_id: text [required],
        // Tag de l'utilisateur
        user_tag: text [nullable],
        // Raison de la suspension
        reason: text [nullable],
        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "suspended_inviters_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, user_id) as "suspended_inviters_guildId_userId_key",
        ],
    },
}
