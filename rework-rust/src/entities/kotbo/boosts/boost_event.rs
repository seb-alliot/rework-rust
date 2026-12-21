use runique::prelude::*;

model! {
    BoostEvent,
    table: "boost_events",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        // START | STOP
        kind: text [required, column: "type"],
        // `premiumSince` du boost concerné : date de début, aussi pour un STOP.
        boosting_since: timestamp [nullable],
        // START : date de début réelle du boost (même rattrapé plus tard). STOP : constat de l'arrêt.
        created_at: timestamp [auto_now],
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "boost_events_guildId_createdAt_idx",
            (guild_id, user_id, created_at) as "boost_events_guildId_userId_createdAt_idx",
        ],
    },
}
