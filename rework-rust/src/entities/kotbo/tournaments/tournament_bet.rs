use runique::prelude::*;

// Pronostics d'un match : le pari libre (module Paris) ouvert par le staff sur son issue.
// Tranché au premier résultat saisi, remboursé si le tournoi est annulé, rouvert ou supprimé.
//
// Pas de relation vers `ClanBet` : le pari vit dans son module, et un pari disparu
// laisse simplement ce lien sans effet.
model! {
    TournamentBet,
    table: "tournament_bets",
    columns: camelCase,
    pk: id => Pk,
    {
        tournament_id: Pk [required],
        guild_id: text [required],
        phase: int [required],
        stage: text [required],
        round: int [required],
        position: int [required],
        // Places du match dans l'ordre des camps du pari : le camp n est `entrantIds[n]`.
        entrant_ids: array(text) [nullable],
        bet_id: text [required, unique],
        // Tranché ou remboursé : plus rien à faire.
        closed_at: timestamp [nullable],

        created_at: timestamp [auto_now],

        // Un seul pari par match.
    },
    relations: {
        belongs_to: Tournament via tournament_id [cascade, cascade] as "tournament_bets_tournamentId_fkey",
    },
    meta: {
        unique_together: [
            (tournament_id, phase, stage, round, position) as "tournament_bets_tournamentId_phase_stage_round_position_key",
        ],
    },
}
