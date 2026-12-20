use runique::prelude::*;

// Journal d'un duel d'arene.
//
// Le defenseur n'est pas connecte quand le duel a lieu : ce journal est le seul moyen
// pour lui de savoir qu'il a ete attaque, et par qui.
model! {
    RpgArenaMatch,
    table: "rpg_arena_matches",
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

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, created_at),
            (guild_id, opponent_id, created_at),
        ],
    },
}
