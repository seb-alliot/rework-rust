use runique::prelude::*;

// Résultat d'un match, saisi par le staff. Retenu par le moteur tant que les participants
// enregistrés sont toujours ceux du match : corriger en amont rend la suite caduque.
model! {
    TournamentResult,
    table: "tournament_results",
    pk: id => Pk,
    {
        tournament_id: Pk [required],
        guild_id: text [required],
        phase: int [required],
        stage: text [required],
        round: int [required],
        position: int [required],
        entrant_ids: json [default: "[]"],
        // Duel : manches gagnées par chacun. Manche à points : place de chacun.
        scores: json [default: "[]"],
        // Membre du staff qui l'a saisi, pour le journal.
        reported_by: text [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Tournament via tournament_id [cascade],
    },
    meta: {
        unique_together: [(tournament_id, phase, stage, round, position) as "tournament_results_key"],
    },
}
