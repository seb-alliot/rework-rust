use runique::prelude::*;

// Dette de points de clan d'un membre.
//
// Ouverte quand un membre engage plus de points qu'il n'en a (paris à crédit),
// elle est prélevée sur ses gains futurs avant tout crédit au classement.
//
// Volontairement **sans saison** : une dette rattachée à la saison en cours
// s'effacerait en attendant la clôture, ce qui reviendrait à offrir la mise à
// qui parie au mauvais moment. Elle suit le membre jusqu'à remboursement.
//
// Concept de la couche clans, pas des paris : c'est ce qui permet aux gains de
// toutes origines (progression, boost) de rembourser sans que les
// clans aient à connaître le module qui a creusé la dette.
// État des dettes à la clôture d'une saison, pour que le retour arrière en
// restaure l'exact montant.
//
// La dette n'a pas de saison : elle suit le membre et se rembourse au fil de
// ses gains, sans jamais repartir de zéro. Rien ne permettait donc de revenir
// à ce qu'il devait à la fin d'une saison donnée - un membre qui devait 500 à
// la fin de la saison 1 et n'en devait plus que 100 deux saisons plus tard
// gardait ses 100 après un retour arrière, alors que la saison 1 s'était
// close sur 500.
//
// L'instantané est pris avant l'éventuelle remise à zéro des dettes, qui
// appartient à l'ouverture de la saison suivante : annuler une clôture doit
// aussi annuler sa purge.
model! {
    ClanDebtSnapshot,
    table: "clan_debt_snapshots",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // Saison qui vient de se clore.
        season: int [required],
        user_id: text [required],
        amount: int [required],
        source: text [default: "BET"],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "clan_debt_snapshots_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, season, user_id) as "clan_debt_snapshots_guildId_season_userId_key",
        ],
        indexes: [
            (guild_id, season) as "clan_debt_snapshots_guildId_season_idx",
        ],
    },
}
