use runique::prelude::*;

// Joueur d'une équipe. Le plus ancien en est le capitaine : s'il part, le suivant prend sa place.
model! {
    TournamentTeamMember,
    table: "tournament_team_members",
    pk: id => Pk,
    {
        team_id: Pk [required],
        tournament_id: text [required],
        guild_id: text [required],
        user_id: text [required],
        // Nom affiché, recopié à l'arrivée.
        name: text [required],

        created_at: timestamp_tz [auto_now],

        // Une seule équipe par membre et par tournoi.
    },
    relations: {
        belongs_to: TournamentTeam via team_id [cascade],
    },
    meta: {
        unique_together: [(tournament_id, user_id)],
        indexes: [
            (team_id, created_at),
            (user_id),
        ],
    },
}
