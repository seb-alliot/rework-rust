use runique::prelude::*;

// Un participant : un membre inscrit par le bouton ou par le staff, ou un nom libre
// saisi par le staff (équipe, invité hors du serveur).
//
// Les résultats citent cet id, pas le membre : remplacer la personne derrière une
// place garde ses matchs déjà joués.
model! {
    TournamentEntrant,
    table: "tournament_entrants",
    columns: camelCase,
    pk: id => Pk,
    {
        tournament_id: Pk [required],
        guild_id: text [required],
        // Membre Discord ; null pour un nom libre.
        user_id: text [nullable],
        // Nom affiché, recopié à l'inscription : le pseudo du membre peut changer ensuite.
        name: text [required],
        // Ordre des têtes de série ; le moteur renumérote de 1 à n dans cet ordre, la date
        // d'inscription départageant deux valeurs égales.
        seed: int [default: 0],
        // Forfait déclaré par le staff : ses matchs pas encore joués reviennent à ses adversaires.
        withdrawn_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],

        // Un membre une seule fois par tournoi ; les noms libres (userId null) ne se gênent pas.
    },
    relations: {
        belongs_to: Tournament via tournament_id [cascade, cascade] as "tournament_entrants_tournamentId_fkey",
        has_one: TournamentTeam via entrant_id as team,
    },
    meta: {
        unique_together: [
            (tournament_id, user_id) as "tournament_entrants_tournamentId_userId_key",
        ],
        indexes: [
            (tournament_id, seed) as "tournament_entrants_tournamentId_seed_idx",
        ],
    },
}
