use runique::prelude::*;

// Un tournoi : des phases enchaînées, des participants, les résultats saisis par le staff.
//
// DRAFT : brouillon, rien n'est public. REGISTRATION : message posé, inscriptions
// ouvertes par bouton. RUNNING : têtes de série figées, résultats saisis, le tableau
// avance tout seul. FINISHED : tous les matchs de la dernière phase sont joués ; corriger
// un résultat peut le faire repasser en cours. CANCELLED : arrêté par le staff.
model! {
    Tournament,
    table: "tournaments",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],

        title: text [required],
        description: text [default: ""],
        // Salon du message d'inscription puis de suivi. Requis pour publier.
        channel_id: text [nullable],
        message_id: text [nullable],

        // DRAFT | REGISTRATION | RUNNING | FINISHED | CANCELLED
        status: text [default: "DRAFT"],

        // Phases, dans l'ordre, lues par `readTournamentPhases` de `@kotbo/shared`.
        // Une fois le tournoi lancé, seuls leur nom et les affiches choisies à la main bougent.
        phases: json_binary [default: "[]"],

        // Participants max par le bouton d'inscription ; 0 = sans limite. Le staff peut en
        // ajouter au-delà depuis le dashboard.
        max_entrants: int [default: 0],
        // Rôles dont l'un est demandé pour s'inscrire ; vide = ouvert à tous.
        required_role_ids: array(text) [nullable, default: []],
        // Rôles dont l'un suffit pour saisir les résultats depuis Discord, en plus de qui gère le
        // serveur ; vide = personne d'autre. Se change aussi pendant le tournoi.
        result_role_ids: array(text) [nullable, default: []],

        // Tournoi de votes : durée du vote de chaque match, en minutes ; 0 = le staff saisit les
        // résultats. Figé au lancement, comme le format.
        vote_minutes: int [default: 0],
        // Votes ouverts en même temps.
        votes_at_once: int [default: 4],

        // Joueurs par équipe au plus ; 1 = tournoi individuel. Au-delà, chaque participant porte
        // une équipe (`TournamentTeam`), créée par un capitaine et rejointe avec son code.
        team_size: int [default: 1],

        // Tirage au sort en direct : heure du départ et temps entre deux noms, en ms. L'ordre est
        // déjà figé dans les têtes de série ; l'heure dit seule combien de noms sont sortis.
        draw_starts_at: timestamp [nullable],
        draw_step_ms: int [default: 0],
        // Message Discord du tirage, le temps qu'il dure ; null ensuite.
        draw_message_id: text [nullable],

        // Début prévu, facultatif : place le tournoi dans le planning avant son lancement.
        scheduled_at: timestamp [nullable],
        published_at: timestamp [nullable],
        started_at: timestamp [nullable],
        finished_at: timestamp [nullable],
        cancelled_at: timestamp [nullable],
        // Administrateur qui l'a créé, pour le journal.
        created_by: text [nullable],
        // Place (TournamentEntrant.id) du dernier champion annoncé aux automatisations : une
        // correction qui rouvre puis referme le tournoi avec le même champion ne l'annonce pas.
        announced_champion_id: text [nullable],
        // Événement planifié Discord, tenu à jour par le bot jusqu'à la fin du tournoi.
        discord_event_id: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "tournaments_guildId_fkey",
        has_many: TournamentEntrant via tournament_id as entrants,
        has_many: TournamentResult via tournament_id as results,
        has_many: TournamentBet via tournament_id as bets,
        has_many: TournamentWaiter via tournament_id as waiters,
        has_many: TournamentVote via tournament_id as votes,
        has_many: TournamentTeam via tournament_id as teams,
        has_many: TournamentMatchSlot via tournament_id as slots,
        has_many: TournamentResultChange via tournament_id as changes,
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "tournaments_guildId_createdAt_idx",
        ],
    },
}
