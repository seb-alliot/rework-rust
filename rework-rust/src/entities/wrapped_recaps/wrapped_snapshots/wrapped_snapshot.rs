use runique::prelude::*;

// Un bilan annuel calculé : un par serveur et par membre (`member`), par serveur (`server`, `staff`) ou par
// utilisateur (`global`). Recalculé chaque nuit jusqu'au gel, puis figé (`frozenAt`). Aucun contenu de message.
// `guildId` vaut '' pour le global, `userId` vaut '' pour `server` et `staff` : pas de clé étrangère, la purge
// d'un serveur ou d'un membre passe par `wrappedService`.
model! {
    WrappedSnapshot,
    table: "wrapped_snapshots",
    columns: camelCase,
    pk: (guild_id, user_id, year, kind),
    {
        guild_id: text [required],
        user_id: text [required],
        year: int [required],
        // member | server | global | staff
        kind: text [required],
        schema_version: int [required],
        // full | small
        route: text [default: "full"],
        data: json_binary [required],
        size_bytes: int [default: 0],
        duration_ms: int [nullable],
        computed_at: timestamp [required],
        frozen_at: timestamp [nullable],

        // Partage d'un Wrapped membre : jeton non devinable, révocable. `revokedAt` non nul = lien mort.
        share_token: text [nullable, unique],
        shared_at: timestamp [nullable],
        revoked_at: timestamp [nullable],
    },
    meta: {
        indexes: [
            (year, kind, frozen_at) as "wrapped_snapshots_year_kind_frozenAt_idx",
            (year, kind, computed_at) as "wrapped_snapshots_year_kind_computedAt_idx",
            (user_id, year) as "wrapped_snapshots_userId_year_idx",
        ],
    },
}
