use runique::prelude::*;

// Bannissement d'une instance self-host (bot auto-heberge) rapportant ses
// stats via le ping public. Les deux identifiants (botClientId Discord et
// empreinte machine) sont toujours enregistres ensemble au moment du ban,
// et le blocage matche l'un OU l'autre : impossible de contourner en ne
// changeant qu'un seul des deux.
model! {
    BannedInstance,
    table: "banned_instances",
    pk: id => Pk,
    {
        bot_client_id: text [nullable],
        machine_fingerprint: text [nullable],
        reason: text [nullable],
        // SHUTDOWN | DISABLE_FEATURES
        mode: text [required],
        banned_by: text [required],
        created_at: timestamp_tz [auto_now],
        unbanned_at: timestamp_tz [nullable],
        unbanned_by: text [nullable],
    },
    meta: {
        indexes: [
            (bot_client_id),
            (machine_fingerprint),
            (unbanned_at),
        ],
    },
}
