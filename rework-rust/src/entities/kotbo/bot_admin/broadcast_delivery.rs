use runique::prelude::*;

// Resultat d'envoi serveur par serveur : sans ce detail, un broadcast partiel
// ne remonte qu'un compteur d'echecs sans jamais dire lesquels ni pourquoi.
model! {
    BroadcastDelivery,
    table: "broadcast_deliveries",
    columns: camelCase,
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

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: BroadcastLog via broadcast_id [cascade, cascade] as "broadcast_deliveries_broadcastId_fkey",
    },
    meta: {
        indexes: [
            (broadcast_id) as "broadcast_deliveries_broadcastId_idx",
            (guild_id) as "broadcast_deliveries_guildId_idx",
            (status) as "broadcast_deliveries_status_idx",
        ],
    },
}
