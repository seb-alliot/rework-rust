use runique::prelude::*;

// Marque une saison dont le podium des parieurs a déjà été récompensé.
//
// La ligne est posée avant le premier versement, et son unicité fait foi : une
// clôture qui n'arrive pas à l'écrire est une clôture déjà passée, elle
// s'arrête là. Sans elle, deux clôtures de la même saison - deux clics sur la
// remise à zéro qui lisent le même numéro avant de l'incrémenter, ou un cron
// qui repasse pendant que le précédent travaille encore - versaient les primes
// deux fois.
//
// Effacée par un retour arrière, qui rend la saison à récompenser de nouveau.
model! {
    ClanBetSeasonAward,
    table: "clan_bet_season_awards",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // Saison qui vient de se clore, celle dont le palmarès est récompensé.
        season: int [required],

        // Renseignés une fois les primes versées, pour que la table dise aussi ce
        // que la clôture a coûté.
        laureates: int [default: 0],
        awarded_points: int [default: 0],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "clan_bet_season_awards_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, season) as "clan_bet_season_awards_guildId_season_key",
        ],
    },
}
