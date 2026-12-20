use runique::prelude::*;

// Vote en cours sur un match. La ligne disparaît avec ses voix une fois le résultat
// enregistré : seul le message Discord garde le décompte.
model! {
    TournamentVote,
    table: "tournament_votes",
    pk: id => Pk,
    {
        tournament_id: Pk [required],
        guild_id: text [required],
        phase: int [required],
        stage: text [required],
        round: int [required],
        position: int [required],
        // Places du match dans son ordre : le choix n est `entrantIds[n]`.
        entrant_ids: json [default: "[]"],
        channel_id: text [required],
        // null le temps de poster le message.
        message_id: text [nullable],
        ends_at: timestamp_tz [required],

        created_at: timestamp_tz [auto_now],

        // Un seul vote ouvert par match.
    },
    relations: {
        belongs_to: Tournament via tournament_id [cascade],
        has_many: TournamentVoteBallot via vote_id as ballots,
    },
    meta: {
        unique_together: [(tournament_id, phase, stage, round, position)],
        indexes: [(ends_at)],
    },
}
