use runique::prelude::*;

// Resultat d'envoi serveur par serveur : sans ce detail, un broadcast partiel
// ne remonte qu'un compteur d'echecs sans jamais dire lesquels ni pourquoi.
model! {
    BroadcastDelivery,
    table: "broadcast_deliveries",
    pk: id => Pk,
    {
        broadcast_id: Pk [required],
        guild_id: text [required],
        guild_name: text [required],
        channel_id: text [nullable],
        channel_name: text [nullable],
        // SENT | FAILED | SKIPPED
        status: text [required],
        reason: text [nullable],
        message_id: text [nullable],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: BroadcastLog via broadcast_id [cascade],
    },
    meta: {
        indexes: [
            (broadcast_id),
            (guild_id),
            (status),
        ],
    },
}
