use runique::prelude::*;

// ============================================================================
// CONFESSIONS ANONYMES
// ============================================================================
// Le message publié ne porte aucun nom. `authorId` reste en base pour qu'un
// administrateur puisse révéler l'auteur en cas d'abus (/confession reveler) :
// chaque révélation est tracée dans le salon staff. Une confession retirée par
// le staff (/confession supprimer) garde sa ligne : le message Discord disparaît,
// la trace et l'auteur restent.
model! {
    Confession,
    table: "confessions",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // Numéro affiché (« Confession #12 »), propre à chaque serveur.
        number: int [required],
        author_id: text [required],
        content: text [required],
        // Salon de publication : il peut changer ensuite, le retrait vise celui-ci.
        channel_id: text [nullable],
        message_id: text [nullable],
        revealed_at: timestamp [nullable],
        revealed_by: text [nullable],
        deleted_at: timestamp [nullable],
        deleted_by: text [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "confessions_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, number) as "confessions_guildId_number_key",
        ],
        indexes: [
            (guild_id, author_id, created_at) as "confessions_guildId_authorId_createdAt_idx",
        ],
    },
}
