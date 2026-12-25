use runique::prelude::*;

// Bilan d'un joueur au comptage. score = bons nombres - 100 par erreur,
// tenu en colonne pour trier le classement en base.
model! {
    FunCountingPlayer,
    table: "fun_counting_players",
    columns: camelCase,
    pk: (guild_id, user_id),
    {
        guild_id: text [required],
        user_id: text [required],
        correct: int [default: 0],
        failed: int [default: 0],
        score: int [default: 0],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "fun_counting_players_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, score) as "fun_counting_players_guildId_score_idx",
        ],
    },
}
