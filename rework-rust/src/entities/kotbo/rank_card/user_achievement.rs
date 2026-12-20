use runique::prelude::*;

// Succès acquis, identifiés par le catalogue de `@kotbo/shared`. Seuls les
// succès non révocables sont écrits : une fois obtenus, ils restent même si la
// métrique qui les a débloqués redescend (abonnement résilié, XP réinitialisée).
//
// Les succès manuels (« Chercheur de bug », « Contributeur »…) sont écrits et
// supprimés depuis le panel admin : `grantedBy` et `note` ne sont renseignés
// que pour eux.
model! {
    UserAchievement,
    table: "user_achievements",
    pk: id => Pk,
    {
        user_id: text [required],
        achievement_id: text [required],
        unlocked_at: timestamp_tz [auto_now],
        granted_by: text [nullable],
        note: text [nullable],
    },
    meta: {
        unique_together: [(user_id, achievement_id)],
        indexes: [(achievement_id)],
    },
}
