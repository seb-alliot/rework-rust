use runique::prelude::*;

// Historique des résultats : une ligne par saisie, correction ou effacement, avec de quoi
// revenir à l'état d'avant. La dernière ligne pas encore annulée est la seule annulable.
model! {
    TournamentResultChange,
    table: "tournament_result_changes",
    columns: camelCase,
    pk: id => Pk,
    {
        tournament_id: Pk [required],
        guild_id: text [required],
        phase: int [required],
        stage: text [required],
        round: int [required],
        position: int [required],
        // Numéro du match affiché au moment de la saisie.
        match_number: int [required],
        entrant_ids: array(text) [nullable],
        // Résultat enregistré ; vide pour un effacement.
        scores: array(i32) [nullable],
        // Résultat remplacé ; vide s'il n'y en avait pas.
        previous_entrant_ids: array(text) [nullable],
        previous_scores: array(i32) [nullable],
        // Membre du staff qui l'a fait ; null pour un vote des membres.
        changed_by: text [nullable],
        undone_at: timestamp [nullable],
        undone_by: text [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Tournament via tournament_id [cascade, cascade] as "tournament_result_changes_tournamentId_fkey",
    },
    meta: {
        indexes: [
            (tournament_id, created_at) as "tournament_result_changes_tournamentId_createdAt_idx",
        ],
    },
}
