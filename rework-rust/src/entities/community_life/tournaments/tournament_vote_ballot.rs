use runique::prelude::*;

// Voix d'un membre ; revoter remplace son choix.
model! {
    TournamentVoteBallot,
    table: "tournament_vote_ballots",
    columns: camelCase,
    pk: (vote_id, user_id),
    {
        vote_id: Pk [required],
        user_id: text [required],
        choice: int [required],
    },
    relations: {
        belongs_to: TournamentVote via vote_id [cascade, cascade] as "tournament_vote_ballots_voteId_fkey",
    },
}
