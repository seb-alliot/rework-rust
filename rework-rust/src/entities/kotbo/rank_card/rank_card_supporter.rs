use runique::prelude::*;

// Ancienneté continue d'un payeur, pour les succès « Mécène ».
//
// `billing_events` est purgé au bout de 90 jours et `Guild.activatedAt` est
// réécrit à chaque synchronisation : aucun des deux ne permet de dire depuis
// quand quelqu'un paie. `streakStartedAt` repart de zéro quand la période
// couverte a expiré depuis plus que le délai de grâce.
model! {
    RankCardSupporter,
    table: "rank_card_supporters",
    columns: camelCase,
    pk: user_id => Pk,
    {
        streak_started_at: timestamp [required],
        covered_until: timestamp [required],
        updated_at: timestamp [auto_now_update],
    },
}
