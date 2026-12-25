use runique::prelude::*;

// Résultat d'un match, saisi par le staff. Retenu par le moteur tant que les participants
// enregistrés sont toujours ceux du match : corriger en amont rend la suite caduque.
model! {
    TournamentResult,
    table: "tournament_results",
    columns: camelCase,
    pk: id => Pk,
    {
        tournament_id: Pk [required],
        guild_id: text [required],
        phase: int [required],
        stage: text [required],
        round: int [required],
        position: int [required],
        entrant_ids: array(text) [nullable],
        // Duel : manches gagnées par chacun. Manche à points : place de chacun.
        scores: array(i32) [nullable],
        // Membre du staff qui l'a saisi, pour le journal.
        reported_by: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Tournament via tournament_id [cascade, cascade] as "tournament_results_tournamentId_fkey",
    },
    meta: {
        unique_together: [
            (tournament_id, phase, stage, round, position) as "tournament_results_tournamentId_phase_stage_round_position_key",
        ],
    },
}
