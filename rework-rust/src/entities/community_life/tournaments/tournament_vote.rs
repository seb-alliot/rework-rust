use runique::prelude::*;

// Vote en cours sur un match. La ligne disparaît avec ses voix une fois le résultat
// enregistré : seul le message Discord garde le décompte.
model! {
    TournamentVote,
    table: "tournament_votes",
    columns: camelCase,
    pk: id => Pk,
    {
        tournament_id: Pk [required],
        guild_id: text [required],
        phase: int [required],
        stage: text [required],
        round: int [required],
        position: int [required],
        // Places du match dans son ordre : le choix n est `entrantIds[n]`.
        entrant_ids: array(text) [nullable],
        channel_id: text [required],
        // null le temps de poster le message.
        message_id: text [nullable],
        ends_at: timestamp [required],

        created_at: timestamp [auto_now],

        // Un seul vote ouvert par match.
    },
    relations: {
        belongs_to: Tournament via tournament_id [cascade, cascade] as "tournament_votes_tournamentId_fkey",
        has_many: TournamentVoteBallot via vote_id as ballots,
    },
    meta: {
        unique_together: [
            (tournament_id, phase, stage, round, position) as "tournament_votes_tournamentId_phase_stage_round_position_key",
        ],
        indexes: [
            (ends_at) as "tournament_votes_endsAt_idx",
        ],
    },
}
