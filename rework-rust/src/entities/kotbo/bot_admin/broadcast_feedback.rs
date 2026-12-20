use runique::prelude::*;

// Retour libre laissé via le formulaire d'une demande d'avis.
model! {
    BroadcastFeedback,
    table: "broadcast_feedbacks",
    pk: id => Pk,
    {
        broadcast_id: Pk [required],
        user_id: text [required],
        guild_id: text [required],
        content: text [required],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: BroadcastLog via broadcast_id [cascade],
    },
    meta: {
        indexes: [(broadcast_id, created_at)],
    },
}
