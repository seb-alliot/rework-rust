use runique::prelude::*;

// Retour libre laissé via le formulaire d'une demande d'avis.
model! {
    BroadcastFeedback,
    table: "broadcast_feedbacks",
    columns: camelCase,
    pk: id => Pk,
    {
        broadcast_id: Pk [required],
        user_id: text [required],
        guild_id: text [required],
        content: text [required],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: BroadcastLog via broadcast_id [cascade, cascade] as "broadcast_feedbacks_broadcastId_fkey",
    },
    meta: {
        indexes: [
            (broadcast_id, created_at) as "broadcast_feedbacks_broadcastId_createdAt_idx",
        ],
    },
}
