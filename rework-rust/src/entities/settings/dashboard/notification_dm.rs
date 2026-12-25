use runique::prelude::*;

// MP en attente : regroupés s'ils arrivent rapprochés, ou gardés pour le
// résumé quotidien (`digest`). Une ligne envoyée est supprimée.
model! {
    NotificationDm,
    table: "notification_dms",
    columns: camelCase,
    pk: id => Pk,
    {
        user_id: text [required],
        guild_id: text [required],
        kind: text [required],
        category: text [required],
        title: text [required],
        message: text [required],
        severity: text [default: "INFO"],
        // Lien absolu, déjà porteur de ?guild=
        link: text [nullable],
        digest: bool [default: false],

        send_after: timestamp [required],
        // Pris par un passage d'envoi : évite le doublon entre shards
        claimed_at: timestamp [nullable],
        created_at: timestamp [auto_now],
    },
    meta: {
        indexes: [
            (send_after, claimed_at) as "notification_dms_sendAfter_claimedAt_idx",
            (user_id) as "notification_dms_userId_idx",
        ],
    },
}
