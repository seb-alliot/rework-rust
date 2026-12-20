use runique::prelude::*;

// Rébus écrits par le staff pour le salon « Rébus emoji ».
model! {
    FunEmojiRiddle,
    table: "fun_emoji_riddles",
    pk: id => Pk,
    {
        guild_id: text [required],
        emojis: text [required],
        // Réponses acceptées, comparées sans accents, casse ni ponctuation.
        answers: json [default: "[]"],
        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [(guild_id)],
    },
}
