use runique::prelude::*;

// Journal d'un duel d'arene.
//
// Le defenseur n'est pas connecte quand le duel a lieu : ce journal est le seul moyen
// pour lui de savoir qu'il a ete attaque, et par qui.
model! {
    RpgArenaMatch,
    table: "rpg_arena_matches",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],

        challenger_id: text [required],
        opponent_id: text [required],
        winner_id: text [required],

        // Points echanges, toujours positifs : le gagnant les prend, le perdant les cede.
        rating_change: int [default: 0],
        challenger_rating_after: int [default: 0],
        opponent_rating_after: int [default: 0],

        // Recompense versee au vainqueur, en pieces.
        coins_awarded: int [default: 0],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_arena_matches_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "rpg_arena_matches_guildId_createdAt_idx",
            (guild_id, opponent_id, created_at) as "rpg_arena_matches_guildId_opponentId_createdAt_idx",
        ],
    },
}
