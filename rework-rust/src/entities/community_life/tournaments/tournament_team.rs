use runique::prelude::*;

// Équipe d'un tournoi : elle tient soit une place (`entrant`), soit un rang de la liste
// d'attente (`waiter`), qui porte son nom. Retirer l'un ou l'autre emporte l'équipe.
model! {
    TournamentTeam,
    table: "tournament_teams",
    columns: camelCase,
    pk: id => Pk,
    {
        tournament_id: Pk [required],
        guild_id: text [required],
        entrant_id: Pk [nullable, unique],
        waiter_id: Pk [nullable, unique],
        // Donné par le capitaine à ses joueurs pour qu'ils la rejoignent.
        code: text [required],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Tournament via tournament_id [cascade, cascade] as "tournament_teams_tournamentId_fkey",
        belongs_to: TournamentEntrant via entrant_id [cascade, cascade] as "tournament_teams_entrantId_fkey",
        belongs_to: TournamentWaiter via waiter_id [cascade, cascade] as "tournament_teams_waiterId_fkey",
        has_many: TournamentTeamMember via team_id as members,
    },
    meta: {
        unique_together: [
            (tournament_id, code) as "tournament_teams_tournamentId_code_key",
        ],
    },
}
