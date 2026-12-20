use runique::prelude::*;

// Voix d'un membre ; revoter remplace son choix.
model! {
    TournamentVoteBallot,
    table: "tournament_vote_ballots",
    pk: id => Pk,
    {
        vote_id: Pk [required],
        user_id: text [required],
        choice: int [required],
    },
    relations: {
        belongs_to: TournamentVote via vote_id [cascade],
    },
    meta: {
        unique_together: [(vote_id, user_id)],
    },
}
