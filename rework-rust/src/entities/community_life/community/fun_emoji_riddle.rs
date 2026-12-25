use runique::prelude::*;

// Rébus écrits par le staff pour le salon « Rébus emoji ».
model! {
    FunEmojiRiddle,
    table: "fun_emoji_riddles",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        emojis: text [required],
        // Réponses acceptées, comparées sans accents, casse ni ponctuation.
        answers: array(text) [nullable],
        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "fun_emoji_riddles_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id) as "fun_emoji_riddles_guildId_idx",
        ],
    },
}
