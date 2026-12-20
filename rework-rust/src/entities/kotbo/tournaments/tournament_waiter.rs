use runique::prelude::*;

// Liste d'attente d'un tournoi complet, par date d'arrivée. Une place libérée avant le
// lancement revient au premier ; ensuite, la liste sert au staff à trouver un remplaçant.
model! {
    TournamentWaiter,
    table: "tournament_waiters",
    pk: id => Pk,
    {
        tournament_id: Pk [required],
        guild_id: text [required],
        // Le membre ou, pour une équipe, son capitaine.
        user_id: text [required],
        // Nom affiché, recopié à l'arrivée comme pour un participant ; celui de l'équipe s'il y en a une.
        name: text [required],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Tournament via tournament_id [cascade],
        has_one: TournamentTeam via waiter_id as team,
    },
    meta: {
        unique_together: [(tournament_id, user_id)],
        indexes: [(tournament_id, created_at)],
    },
}
