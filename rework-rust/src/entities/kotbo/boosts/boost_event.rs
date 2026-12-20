use runique::prelude::*;

model! {
    BoostEvent,
    table: "boost_events",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        // START | STOP
        kind: text [required],
        // `premiumSince` du boost concerné : date de début, aussi pour un STOP.
        boosting_since: timestamp_tz [nullable],
        // START : date de début réelle du boost (même rattrapé plus tard). STOP : constat de l'arrêt.
        created_at: timestamp_tz [auto_now],
    },
    meta: {
        indexes: [
            (guild_id, created_at),
            (guild_id, user_id, created_at),
        ],
    },
}
