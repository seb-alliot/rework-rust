use runique::prelude::*;

// Classement d'arene d'un joueur.
//
// Table a part plutot que des colonnes sur `RpgProfile` : le classement se lit et
// s'ecrit sur des chemins qui n'ont rien a voir avec le reste du profil, et la table
// porte son propre index de classement sans alourdir toutes les lectures de profil.
model! {
    RpgArenaRecord,
    table: "rpg_arena_records",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],

        // Points de classement. Tout le monde part de `ARENA_START_RATING`.
        rating: int [default: 1000],
        best_rating: int [default: 1000],
        wins: int [default: 0],
        losses: int [default: 0],
        // Serie en cours : positive pour des victoires, negative pour des defaites.
        streak: int [default: 0],

        last_match_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_arena_records_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, user_id) as "rpg_arena_records_guildId_userId_key",
        ],
        indexes: [
            (guild_id, rating) as "rpg_arena_records_guildId_rating_idx",
        ],
    },
}
