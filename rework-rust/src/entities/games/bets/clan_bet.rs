use runique::prelude::*;

// Pari en points de clan, du duel nominatif au pari libre à plusieurs camps.
//
// Un pari est toujours un ensemble de camps qui se disputent un pot. Le duel
// n'est qu'un cas particulier - deux camps d'une place - et c'est ce qui permet
// à un seul moteur de résolution de couvrir le duel, le pool et les équipes :
// le camp désigné gagnant se partage le pot, point.
//
// Les mises sont prélevées à l'entrée, quand chacun rejoint. Un prélèvement
// différé obligerait à réserver les points promis, à revérifier la solvabilité
// de tout le monde à la clôture des inscriptions, et à gérer un prélèvement
// groupé qui peut échouer à moitié. Ici, on paie ce qu'on voit à l'écran au
// moment où on clique, et un pari qui n'aboutit pas rembourse.
model! {
    ClanBet,
    table: "clan_bets",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        channel_id: text [required],
        message_id: text [nullable],
        // Fil de discussion ouvert sous l'annonce, pour les échanges entre parieurs.
        thread_id: text [nullable],

        // Auteur du pari. Il est aussi participant : sa mise part dès la création.
        author_id: text [required],

        // DUEL | POOL | TEAMS
        //
        // Contraint la saisie, pas la résolution : DUEL impose deux camps d'une
        // place, POOL un camp par participant, TEAMS des camps librement peuplés.
        shape: text [default: "DUEL"],

        // TARGETED | OPEN
        //
        // `TARGETED` n'ouvre le pari qu'aux membres invités, matérialisés par des
        // participants `INVITED` ; `OPEN` laisse n'importe qui rejoindre.
        access: text [default: "TARGETED"],

        // PER_MEMBER | PER_SIDE
        //
        // `PER_MEMBER` : chacun mise `stake`, et un camp en sous-nombre gagne
        // mécaniquement une meilleure cote. `PER_SIDE` : chaque camp engage `stake`
        // au total, divisé entre ses places - ce qui n'a de sens qu'avec des camps à
        // effectif fixe, sans quoi la mise de chacun changerait à chaque arrivée,
        // après son propre prélèvement.
        stake_mode: text [default: "PER_MEMBER"],

        subject: text [required],
        // Mise de référence : par personne en `PER_MEMBER`, par camp en `PER_SIDE`.
        // Ce que chaque participant doit réellement engager est figé sur sa ligne.
        stake: int [required],
        season: int [default: 1],

        // PENDING | LOCKED | ACTIVE | RESOLVED | REFUNDED | DECLINED | CANCELLED | EXPIRED
        //
        // `PENDING` couvre les inscriptions, qui portent déjà de l'argent puisque
        // chacun paie en entrant : toute fin sans verdict rembourse, y compris une
        // expiration ou un refus.
        //
        // `LOCKED` est un état de passage : il est posé par une écriture
        // conditionnelle avant de toucher aux points, ce qui empêche deux clics
        // simultanés de prélever ou de verser deux fois.
        status: text [default: "PENDING"],

        // Clôture des inscriptions. Au-delà, le pari démarre s'il a de quoi opposer
        // au moins deux camps, et rembourse tout le monde sinon.
        expires_at: timestamp [required],

        // Camp désigné vainqueur. Ses membres se partagent le pot au prorata de ce
        // qu'ils ont réellement engagé.
        winning_side_id: text [nullable],
        resolved_by_id: text [nullable],
        resolved_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],

        // Balayage des inscriptions échues.
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "clan_bets_guildId_fkey",
        has_many: ClanBetSide via bet_id as sides,
        has_many: ClanBetParticipant via bet_id as participants,
    },
    meta: {
        indexes: [
            (guild_id, status, expires_at) as "clan_bets_guildId_status_expiresAt_idx",
            (guild_id, season, status) as "clan_bets_guildId_season_status_idx",
        ],
    },
}
